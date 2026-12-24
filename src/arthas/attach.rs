use super::{Target, jdk};
use anyhow::{Context, Result, bail, ensure};
use std::{
    env, fs,
    net::TcpListener,
    path::PathBuf,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};
fn arthas_dir() -> Result<PathBuf> {
    if let Some(file) =
        env::var_os("ARTHAS_FOX_ARTHAS_HOME").or_else(|| env::var_os("STUDIO_ARTHAS_HOME"))
    {
        return Ok(file.into());
    }
    let home =
        PathBuf::from(env::var_os("USERPROFILE").context("缺少 USERPROFILE")?).join(".arthas/lib");
    fs::read_dir(home)
        .context("请安装 Arthas 4 或设置 ARTHAS_FOX_ARTHAS_HOME")?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("arthas/arthas-core.jar").is_file())
        .max_by_key(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .split('.')
                .map(|s| s.parse::<u32>().unwrap_or(0))
                .collect::<Vec<_>>()
        })
        .map(|p| p.join("arthas"))
        .context("未找到 Arthas 安装目录")
}

impl Target {
    /// 向目标 JVM 挂载 Arthas，并核对本机 HTTP 端口返回的 PID。
    ///
    /// 端口已占用时只核验已有服务。挂载后关闭客户端不会卸载代理。
    ///
    /// # Errors
    ///
    /// 端口无效、代理文件缺失、挂载失败或 PID 不符时返回错误。
    /// 子进程超时后应先核对端口状态，目标 JVM 可能已加载代理。
    pub fn attach(self) -> Result<Self> {
        ensure!(self.port != 0, "请输入有效端口");
        if TcpListener::bind(("127.0.0.1", self.port)).is_err() {
            self.verify()?;
            return Ok(self);
        }
        let dir = arthas_dir()?;
        let core = dir.join("arthas-core.jar");
        let agent = dir.join("arthas-agent.jar");
        ensure!(
            core.is_file() && agent.is_file(),
            "请将 ARTHAS_FOX_ARTHAS_HOME 指向含 core 和 agent 的 Arthas 4 目录"
        );
        // Arthas 4.3.6 的启动包装器即使收到 -1 也会探测 Telnet。
        // 直接使用 core 入口和单横线参数，才能保持 Telnet 关闭。
        let mut child = jdk("java")
            .arg("-jar")
            .arg(&core)
            .arg("-pid")
            .arg(self.pid.to_string())
            .arg("-core")
            .arg(&core)
            .arg("-agent")
            .arg(agent)
            .args([
                "-target-ip",
                "127.0.0.1",
                "-telnet-port",
                "-1",
                "-http-port",
            ])
            .arg(self.port.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                ensure!(
                    status.success(),
                    "挂载失败，请核对 JVM 权限和端口，已挂载时请直接连接原端口"
                );
                break;
            }
            if start.elapsed() > Duration::from_secs(30) {
                let _ = child.kill();
                let _ = child.wait();
                bail!("挂载超时，请检查原端口的连接状态")
            }
            thread::sleep(Duration::from_millis(100));
        }
        self.verify()?;
        Ok(self)
    }
}
