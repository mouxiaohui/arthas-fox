use super::{MainWindow, Pending, read};
use anyhow::{Context as _, Result, ensure};
use arthas_fox::arthas::{self, Target};
use gpui_kit::{App, Context, Window};

impl MainWindow {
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
                s.processes = ps;
                Ok(())
            },
        )
    }
    fn connected(&mut self, target: Target, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        self.target = Some(target);
        self.reset_target(w, cx);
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
