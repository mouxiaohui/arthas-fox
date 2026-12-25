use anyhow::{Context, Result, ensure};
use std::{env, path::PathBuf, process::Command};

/// `jps -l` 返回的本机 JVM 快照，进程可能在用户选择前退出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    /// 扫描时的进程号，挂载后仍需核验。
    pub pid: u32,
    /// `jps` 输出的主类名或 JAR 路径。
    pub name: String,
}

impl Process {
    /// 取主类短名或 JAR 文件名，仅用于显示。
    pub fn display_name(&self) -> &str {
        if self.name.ends_with(".jar") {
            self.name.rsplit(['\\', '/']).next()
        } else {
            self.name.rsplit('.').next()
        }
        .unwrap_or(&self.name)
    }
}

/// 按客户端的 JDK 查找顺序构造命令，找不到指定工具时交由 `PATH` 解析。
///
/// `tool` 使用 `java`、`jps` 等不带扩展名的工具名。调用方负责启动进程。
pub fn jdk(tool: &str) -> Command {
    let name = format!("{tool}.exe");
    let mut dirs = vec![];
    if let Some(home) =
        env::var_os("ARTHAS_FOX_JAVA_HOME").or_else(|| env::var_os("STUDIO_JAVA_HOME"))
    {
        dirs.push(PathBuf::from(home))
    }
    dirs.push(PathBuf::from(r"D:\Java\jdk21"));
    if let Some(home) = env::var_os("JAVA_HOME") {
        dirs.push(PathBuf::from(home))
    }
    let path = dirs
        .into_iter()
        .map(|d| d.join("bin").join(&name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(tool));
    background_command(path)
}

pub(super) fn background_command(path: PathBuf) -> Command {
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

/// 运行 `jps -l`，排除 Jps 自身和信息不可用的条目，按 PID 升序返回。
///
/// 工具无法启动或退出状态异常时返回错误。
pub fn processes() -> Result<Vec<Process>> {
    let out = jdk("jps")
        .arg("-l")
        .output()
        .context("找不到 jps，请设置 ARTHAS_FOX_JAVA_HOME 指向 JDK")?;
    ensure!(out.status.success(), "jps 执行失败");
    let mut items = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let (id, name) = line.split_once(' ')?;
            let name = name.trim();
            if name.ends_with(".Jps")
                || name.is_empty()
                || name.contains("process information unavailable")
            {
                return None;
            }
            Some(Process {
                pid: id.parse().ok()?,
                name: name.to_owned(),
            })
        })
        .collect::<Vec<_>>();
    items.sort_by_key(|p| p.pid);
    Ok(items)
}
