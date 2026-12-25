//! 多窗口共享的连接提示。缓存不可用时仍可通过进程查找 Arthas。

use super::{KnownPorts, Process, Target};
use anyhow::{Context, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

impl KnownPorts {
    pub(super) fn reconcile(&mut self, processes: &[Process], listeners: &[Target]) {
        self.refresh(processes);
        self.0
            .retain(|&pid, (_, port)| listeners.contains(&Target { pid, port: *port }));
    }
}

fn location() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").context("没有找到 LOCALAPPDATA")?)
            .join("ArthasStudio")
            .join("sessions.json"),
    )
}

fn update(file: &Path, change: impl FnOnce(&mut KnownPorts)) -> Result<KnownPorts> {
    fs::create_dir_all(file.parent().context("缺少缓存目录")?)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(file.with_extension("lock"))?;
    lock.try_lock()?;
    let mut ports = if file.try_exists()? {
        serde_json::from_slice::<KnownPorts>(&fs::read(file)?)?
    } else {
        KnownPorts::default()
    };
    let previous = ports.0.clone();
    change(&mut ports);
    if ports.0 != previous {
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec(&ports)?)?;
        fs::rename(tmp, file)?;
    }
    Ok(ports)
}

pub(super) fn restore(processes: &[Process], listeners: &[Target]) -> Result<KnownPorts> {
    let file = location()?;
    if !file.try_exists()? {
        return Ok(KnownPorts::default());
    }
    update(&file, |ports| ports.reconcile(processes, listeners))
}

pub(super) fn record(target: Target, processes: &[Process]) -> (Target, bool) {
    let result =
        location().and_then(|file| update(&file, |ports| ports.remember(target, processes)));
    (target, result.is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_recovers_only_matching_listeners() -> Result<()> {
        let dir = env::temp_dir().join(format!(
            "arthas-fox-sessions-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let file = dir.join("sessions.json");
        let ps = super::super::tests::processes();
        let a = Target {
            pid: ps[0].pid,
            port: 45678,
        };
        let b = Target {
            pid: ps[1].pid,
            port: 45679,
        };
        update(&file, |ports| ports.remember(a, &ps))?;
        update(&file, |ports| ports.remember(b, &ps))?;
        let restored = update(&file, |ports| ports.reconcile(&ps, &[a, b]))?;
        assert_eq!(restored.0.len(), 2);
        update(&file, |ports| {
            ports.reconcile(
                &ps,
                &[
                    a,
                    Target {
                        pid: a.pid,
                        port: b.port,
                    },
                ],
            )
        })?;
        let reloaded = update(&file, |_| {})?;
        assert_eq!(reloaded.0.len(), 1);
        assert_eq!(reloaded.0[&a.pid].1, a.port);
        fs::remove_file(file.with_extension("lock"))?;
        fs::remove_file(file)?;
        fs::remove_dir(dir)?;
        Ok(())
    }
}
