use super::{MainWindow, Pending, Section, read};
use anyhow::{Context as _, Result};
use arthas_fox::arthas::{self, Process, Target};
use gpui_kit::{App, Context, Window};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

mod cache;

// 缓存只用于展示与候选排序。连接时必须重新查监听归属并验证目标 PID。
#[derive(Clone, Default, Deserialize, Serialize)]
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

    pub(crate) fn known_port(&self, pid: u32) -> Option<u16> {
        self.target
            .filter(|t| t.pid == pid)
            .map(|t| t.port)
            .or_else(|| self.known_ports.0.get(&pid).map(|(_, port)| *port))
    }

    pub(super) fn scan(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut known = self.known_ports.clone();
        self.run(
            "正在发现本机 JVM…",
            w,
            cx,
            move || {
                let ps = arthas::processes()?;
                let listeners = arthas::listening_targets(&ps)?;
                let cached = cache::restore(&ps, &listeners);
                known.reconcile(&ps, &listeners);
                let available = cached.is_ok();
                if let Ok(saved) = cached {
                    known.0.extend(saved.0);
                }
                Ok((ps, known, listeners, available))
            },
            |s, (ps, known, listeners, cached), w, cx| {
                s.status = format!("发现 {} 个 JVM  ·  选择进程即可连接或切换", ps.len());
                if let Some(target) = s.target
                    && s.processes.iter().any(|p| p.pid == target.pid)
                    && (!listeners.contains(&target) || !known.0.contains_key(&target.pid))
                {
                    s.target = None;
                    s.reset_target(w, cx);
                    s.status = format!("PID {} 的连接已失效，请重新选择 JVM", target.pid);
                }
                if !cached {
                    s.status
                        .push_str("  ·  连接缓存不可用，选择进程时仍会查找服务");
                }
                s.known_ports = known;
                s.processes = ps;
                Ok(())
            },
        )
    }
    fn connected(
        &mut self,
        (target, saved): (Target, bool),
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        self.known_ports.remember(target, &self.processes);
        if self.target != Some(target) {
            self.target = Some(target);
            self.reset_target(w, cx);
        }
        self.manual_port = false;
        if self.section == Some(Section::Jvm) {
            self.section = None;
        }
        self.status = format!("已连接 PID {}", target.pid);
        if !saved {
            self.status
                .push_str("  ·  未能保存连接缓存，重启后将重新查找");
        }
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
            self.section = Some(Section::Jvm);
        } else {
            let port = read(&self.port, cx).parse().context("HTTP 端口无效")?;
            let processes = self.processes.clone();
            self.run(
                "正在确认进程号…",
                w,
                cx,
                move || Ok(cache::record(arthas::connect(port)?, &processes)),
                Self::connected,
            )
        }
        Ok(())
    }
    pub(super) fn select_process(
        &mut self,
        process: Process,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.known_port(process.pid);
        self.run(
            "正在查找已有的 Arthas 服务…",
            w,
            cx,
            move || {
                let found = process
                    .existing_target(previous)?
                    .map(|target| cache::record(target, std::slice::from_ref(&process)));
                Ok((process, found))
            },
            |s, (process, found), w, cx| match found {
                Some(target) => s.connected(target, w, cx),
                None => {
                    s.known_ports.0.remove(&process.pid);
                    if s.target.is_some_and(|t| t.pid == process.pid) {
                        s.target = None;
                        s.reset_target(w, cx);
                    }
                    s.status = format!("未发现 PID {} 的 Arthas 服务，请确认是否挂载", process.pid);
                    s.pending = Some(Pending::Attach(process));
                    Ok(())
                }
            },
        );
    }
    pub(super) fn attach(&mut self, process: Process, w: &mut Window, cx: &mut Context<Self>) {
        self.run(
            "正在自动分配端口、挂载并核验 PID…",
            w,
            cx,
            move || {
                Ok(cache::record(
                    process.attach_auto()?,
                    std::slice::from_ref(&process),
                ))
            },
            Self::connected,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn processes() -> [Process; 2] {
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
