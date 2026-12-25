use super::Target;
use crate::invoke::AMBIGUOUS;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::time::Duration;
fn results(v: Value) -> Result<Vec<Value>> {
    ensure!(
        v["state"] == "SUCCEEDED",
        "Arthas 请求失败：{}",
        v["message"]
    );
    ensure!(
        v["body"]["timeExpired"] != true,
        "等待超时，执行结果未知，请先核实再操作"
    );
    let rows = v["body"]["results"]
        .as_array()
        .context("缺少 Arthas 结果")?;
    let status = rows
        .iter()
        .find(|r| r["type"] == "status")
        .context("命令未返回完成状态")?;
    ensure!(
        status["statusCode"] == 0,
        "{}",
        status["message"].as_str().unwrap_or("命令执行失败")
    );
    Ok(rows.clone())
}
pub(super) fn local_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .build()
        .into()
}
pub(super) fn request(port: u16, command: &str) -> Result<Vec<Value>> {
    let mut resp = local_agent(Duration::from_secs(23))
        .post(format!("http://127.0.0.1:{port}/api"))
        .send_json(serde_json::json!({"action":"exec","command":command,"execTimeout":20000}))
        .context("本机 Arthas HTTP 请求失败，请核对端口和认证设置")?;
    results(
        resp.body_mut()
            .with_config()
            .limit(2 * 1024 * 1024)
            .read_json()?,
    )
}
pub(super) fn value(port: u16, command: &str) -> Result<String> {
    let rows = request(port, command)?;
    let row = rows
        .iter()
        .find(|r| r["type"] == "ognl" || r["type"] == "vmtool")
        .context("缺少方法返回值")?;
    let v = &row["value"];
    if let Some(s) = v.as_str() {
        ensure!(
            s != format!("@String[{AMBIGUOUS}]"),
            "没有执行。目标实例数量不是 1，请检查类加载器或改用 Spring Bean"
        );
        return Ok(s.into());
    }
    Ok(serde_json::to_string_pretty(v)?)
}

/// 通过本机已运行的 Arthas 服务读取 PID，端口无效或无法确认 PID 时返回错误。
///
/// 此操作不会向进程加载代理。需要挂载时使用 [`Target::attach`]。
pub fn connect(port: u16) -> Result<Target> {
    ensure!(port != 0, "请输入有效端口");
    let raw = value(
        port,
        "ognl @java.lang.management.ManagementFactory@getRuntimeMXBean().getPid()",
    )?;
    let pid = raw
        .strip_prefix("@Long[")
        .and_then(|s| s.strip_suffix(']'))
        .context("无法确认 JVM 进程号")?
        .parse()?;
    Ok(Target { pid, port })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn errors_are_not_success() {
        assert!(results(json!({"state":"SUCCEEDED","body":{"results":[{"type":"status","statusCode":-1,"message":"failed"}]}})).is_err());
        assert!(results(json!({"state":"SUCCEEDED","body":{"timeExpired":true,"results":[{"type":"status","statusCode":0}]}})).is_err());
    }
}
