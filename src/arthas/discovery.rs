//! 按 JVM 查找本机 Arthas。监听表只提供候选地址，连接前必须核验 PID。

use super::{Process, Target, client::local_agent, process::background_command, processes};
use anyhow::{Context, Result, ensure};
use std::{env, net::TcpListener, path::PathBuf, time::Duration};

fn listeners(table: &str, jvms: &[Process]) -> Vec<Target> {
    table
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let protocol = fields.next()?;
            let local = fields.next()?;
            let remote = fields.next()?;
            // Windows 的状态文案可能本地化。监听行的远端地址固定为 0.0.0.0:0。
            if protocol != "TCP" || remote != "0.0.0.0:0" {
                return None;
            }
            let port = local.strip_prefix("127.0.0.1:")?.parse().ok()?;
            let pid = fields.nth(1)?.parse().ok()?;
            jvms.iter()
                .any(|p| p.pid == pid)
                .then_some(Target { pid, port })
        })
        .collect()
}

/// 读取指定 JVM 在 `127.0.0.1` 上的 TCP 监听地址，用于淘汰过期的连接记录。
///
/// 不发送请求。结果可能包含其他服务，不能据此认定已挂载 Arthas。
/// Windows 系统目录或监听表不可用时返回错误。
pub fn listening_targets(jvms: &[Process]) -> Result<Vec<Target>> {
    let root = env::var_os("SystemRoot").context("找不到 Windows 系统目录")?;
    let output = background_command(PathBuf::from(root).join("System32/netstat.exe"))
        .args(["-ano", "-p", "tcp"])
        .output()
        .context("无法读取本机 TCP 监听端口")?;
    ensure!(output.status.success(), "无法查询本机 TCP 监听端口");
    Ok(listeners(&String::from_utf8_lossy(&output.stdout), jvms))
}

fn is_console(port: u16) -> bool {
    // 仅在用户选择进程后识别静态页面，避免向未知服务发送 Arthas 命令。
    local_agent(Duration::from_secs(1))
        .get(format!("http://127.0.0.1:{port}/index.html"))
        .call()
        .and_then(|mut response| {
            response
                .body_mut()
                .with_config()
                .limit(64 * 1024)
                .read_to_string()
        })
        .is_ok_and(|html| html.contains("<title>Arthas Console</title>"))
}

impl Process {
    /// 查找并核验已有的 Arthas HTTP 服务，不加载代理。优先检查上次核验过的端口。
    ///
    /// 仅识别监听在 `127.0.0.1` 且提供标准控制台的服务。未识别时返回 `None`。
    /// 进程变化、监听表读取失败、旧服务仍监听但无法识别或 PID 核验失败时返回错误。
    pub fn existing_target(&self, previous: Option<u16>) -> Result<Option<Target>> {
        ensure!(
            processes()?.contains(self),
            "进程已退出或发生变化，请刷新 JVM 列表重新选择"
        );
        let mut targets = listening_targets(std::slice::from_ref(self))?;
        targets.sort_by_key(|t| Some(t.port) != previous);
        for &target in &targets {
            if is_console(target.port) {
                target.verify()?;
                return Ok(Some(target));
            }
        }
        ensure!(
            !targets.iter().any(|t| Some(t.port) == previous),
            "上次连接的端口仍由该进程监听，但无法确认 Arthas 服务，已取消重复挂载"
        );
        Ok(None)
    }

    /// 仅在用户确认后调用。再次检查已有服务，仍未发现时才申请本机空闲端口并挂载。
    ///
    /// 进程核验、端口分配或挂载失败时返回错误。超时处理见 [`Target::attach`]。
    pub fn attach_auto(&self) -> Result<Target> {
        if let Some(target) = self.existing_target(None)? {
            return Ok(target);
        }
        let port = TcpListener::bind(("127.0.0.1", 0))
            .context("无法分配本机 Arthas 端口")?
            .local_addr()?
            .port();
        Target {
            pid: self.pid,
            port,
        }
        .attach()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_web_page_is_not_an_arthas_console() {
        use std::{
            io::{BufRead, BufReader, Write},
            thread,
        };
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = server.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut client, _) = server.accept().unwrap();
            let mut request = BufReader::new(&client).lines();
            assert!(
                request
                    .next()
                    .unwrap()
                    .unwrap()
                    .starts_with("GET /index.html ")
            );
            for line in request {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            client
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello")
                .unwrap();
        });
        assert!(!is_console(port));
        handle.join().unwrap();
    }

    #[test]
    fn only_listeners_on_selected_loopback_are_candidates() {
        let table = "
          TCP    127.0.0.1:8563    0.0.0.0:0       LISTENING    42
          TCP    127.0.0.1:8564    0.0.0.0:0       LISTENING    142
          TCP    0.0.0.0:8083      0.0.0.0:0       LISTENING    42
          TCP    127.0.0.1:1234    127.0.0.1:80    ESTABLISHED  42
          TCP    127.0.0.1:53724   0.0.0.0:0       侦听         42
          UDP    127.0.0.1:8000    *:*                          42";
        let ps = [Process {
            pid: 42,
            name: "demo".into(),
        }];
        assert_eq!(
            listeners(table, &ps),
            [
                Target {
                    pid: 42,
                    port: 8563
                },
                Target {
                    pid: 42,
                    port: 53724
                }
            ]
        );
    }
}
