use super::{MainWindow, Pending, Section, read};
use anyhow::{Context as _, Result, ensure};
use arthas_fox::arthas::{self, Process, Target};
use gpui_kit::{App, Context, Window};
use std::collections::HashMap;

// 只记录本窗口核验过的端口，断开后的记录仅用于展示。
#[derive(Default)]
pub(super) struct KnownPorts(HashMap<u32, (String, u16)>);

impl KnownPorts {
    fn remember(&mut self, target: Target, processes: &[Process]) {
        self.0
            .retain(|pid, (_, port)| *pid != target.pid && *port != target.port);
        if let Some(p) = processes.iter().find(|p| p.pid == target.pid) {
            self.0.insert(p.pid, (p.name.clone(), target.port));
        }
    }

    fn refresh(&mut self, processes: &[Process]) {
        self.0
            .retain(|pid, (name, _)| processes.iter().any(|p| p.pid == *pid && p.name == *name));
    }
}

fn filter_processes<'a>(processes: &'a [Process], query: &str) -> Vec<&'a Process> {
    let query = query.trim().to_lowercase();
    processes
        .iter()
        .filter(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.pid.to_string().contains(&query)
        })
        .collect()
}

impl MainWindow {
    pub(crate) fn filtered_processes(&self, cx: &App) -> Vec<&Process> {
        filter_processes(&self.processes, &self.process_query.read(cx).value())
    }

    pub(crate) fn process_detail(&self, pid: u32) -> String {
        if let Some(target) = self.target.filter(|t| t.pid == pid) {
            format!("PID {pid}  ·  端口 {}", target.port)
        } else if let Some((_, port)) = self.known_ports.0.get(&pid) {
            format!("PID {pid}  ·  上次端口 {port}")
        } else {
            format!("PID {pid}")
        }
    }

    pub(super) fn scan(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.run(
            "正在发现本机 JVM…",
            w,
            cx,
            arthas::processes,
            |s, ps, _, _| {
                s.status = format!(
                    "发现 {} 个 JVM  ·  点击进程挂载 Arthas，或直接连接已有端口",
                    ps.len()
                );
                s.known_ports.refresh(&ps);
                s.processes = ps;
                Ok(())
            },
        )
    }
    fn connected(&mut self, target: Target, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        self.known_ports.remember(target, &self.processes);
        self.target = Some(target);
        self.reset_target(w, cx);
        if self.section == Some(Section::Jvm) {
            self.section = None;
        }
        self.status = format!("已连接 PID {}  ·  127.0.0.1:{}", target.pid, target.port);
        Ok(())
    }
    pub(super) fn target(&self) -> Result<Target> {
        self.target.context("请先连接一个本机 JVM")
    }
    pub(super) fn toggle_connection(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        if self.target.take().is_some() {
            self.status = "已断开客户端，未停止 JVM 中的 Arthas".into();
            self.reset_target(w, cx);
        } else {
            let port = read(&self.port, cx).parse().context("HTTP 端口无效")?;
            self.run(
                "正在确认进程号…",
                w,
                cx,
                move || arthas::connect(port),
                Self::connected,
            )
        }
        Ok(())
    }
    pub(super) fn request_attach(&mut self, pid: u32, cx: &App) -> Result<()> {
        ensure!(self.target.is_none(), "请先断开当前连接");
        let port = read(&self.port, cx).parse().context("HTTP 端口无效")?;
        self.pending = Some(Pending::Attach(Target { pid, port }));
        Ok(())
    }
    pub(super) fn attach(
        &mut self,
        target: Target,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(
            read(&self.port, cx) == target.port.to_string(),
            "端口已变更，请重新选择进程"
        );
        self.run(
            "正在挂载并核验 PID…",
            w,
            cx,
            move || target.attach(),
            Self::connected,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn processes() -> [Process; 2] {
        [
            Process {
                pid: 12345,
                name: "demo.OrderApplication".into(),
            },
            Process {
                pid: 8670,
                name: r"C:\apps\auth.jar".into(),
            },
        ]
    }

    #[test]
    fn process_filter_matches_names_and_pid_fragments_in_scan_order() {
        let ps = processes();
        let ids = |query| {
            filter_processes(&ps, query)
                .iter()
                .map(|p| p.pid)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("  "), [12345, 8670]);
        assert_eq!(ids(" orDER "), [12345]);
        assert_eq!(ids("demo."), [12345]);
        assert_eq!(ids("AUTH.jar"), [8670]);
        assert_eq!(ids("67"), [8670]);
        assert!(ids("absent").is_empty());
    }

    #[test]
    fn ports_follow_verified_connections_and_expire_on_process_changes() {
        let mut ps = processes();
        let mut ports = KnownPorts::default();
        let first = Target {
            pid: ps[0].pid,
            port: 8563,
        };
        let second = Target {
            pid: ps[1].pid,
            port: 8564,
        };
        ports.remember(first, &ps);
        ports.remember(second, &ps);
        ports.refresh(&ps);
        assert_eq!(ports.0[&first.pid].1, first.port);
        assert_eq!(ports.0[&second.pid].1, second.port);

        ports.remember(
            Target {
                port: first.port,
                ..second
            },
            &ps,
        );
        assert!(!ports.0.contains_key(&first.pid));
        assert_eq!(ports.0[&second.pid].1, first.port);
        ports.remember(
            Target {
                port: 8565,
                ..first
            },
            &ps,
        );
        ps[0].name = "demo.Other".into();
        ports.refresh(&ps[..1]);
        assert!(ports.0.is_empty());
    }
}
