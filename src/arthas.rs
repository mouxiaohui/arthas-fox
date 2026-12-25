//! 发现本机 JVM，通过 Arthas HTTP 接口查询类和调用方法。
//!
//! [`connect`] 连接已有服务，[`Target::attach`] 可向进程加载代理。
//! 端口可能被其他进程复用，因此执行前还要核对 PID。

mod attach;
mod client;
mod discovery;
mod process;

use crate::invoke::{Draft, Mode, Output, class_name, identifier, loader_option, sample};
use anyhow::{Context, Result, bail, ensure};
pub use client::connect;
use client::{request, value};
pub use discovery::listening_targets;
pub use process::{Process, jdk, processes};
use serde_json::Value;

/// 本机 JVM 及其 Arthas 服务地址。创建该值不会建立连接或校验进程。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// 预期应答的 JVM 进程号。
    pub pid: u32,
    /// 监听在 `127.0.0.1` 上的 HTTP 端口。
    pub port: u16,
}

impl Target {
    /// 重新查询端口对应的 PID。连接失败或进程不符时返回错误。
    pub fn verify(self) -> Result<()> {
        let actual = connect(self.port)?;
        ensure!(
            actual == self,
            "端口 {} 当前对应 PID {}，已停止操作",
            self.port,
            actual.pid
        );
        Ok(())
    }

    /// 按类名搜索已加载的类，最多返回 100 对类名与 ClassLoader 哈希。
    ///
    /// 含点号的输入按完整类名查询，其余按片段匹配。没有匹配项时返回错误。
    pub fn search(self, name: &str) -> Result<Vec<(String, String)>> {
        ensure!(
            class_name(name) && name.len() >= 2,
            "请输入至少两个字符的类名或完整类路径"
        );
        self.verify()?;
        let pattern = if name.contains('.') {
            name.to_string()
        } else {
            format!("*{name}*")
        };
        let rows = request(self.port, &format!("sc -d {pattern}"))?;
        let items = rows
            .iter()
            .filter_map(|r| {
                let cl = &r["classInfo"];
                Some((
                    cl["name"].as_str()?.into(),
                    cl["classLoaderHash"].as_str().unwrap_or_default().into(),
                ))
            })
            .take(100)
            .collect::<Vec<_>>();
        ensure!(
            !items.is_empty(),
            "没有找到已加载的类，请检查类名或先触发类加载"
        );
        Ok(items)
    }
    fn signatures(self, class: &str, hash: &str, method: &str) -> Result<Vec<Signature>> {
        ensure!(
            class_name(class) && (method == "*" || identifier(method)),
            "请输入完整类名及合法方法名"
        );
        let rows = request(
            self.port,
            &format!("sm -d{} {class} {method}", loader_option(hash)?),
        )?;
        let mut found = Vec::new();
        for row in rows {
            let info = &row["methodInfo"];
            let Some(name) = info["methodName"].as_str() else {
                continue;
            };
            let flags = info["modifier"].as_str().unwrap_or("");
            if !identifier(name)
                || !flags.contains("public")
                || flags.contains("bridge")
                || info["declaringClass"] != class
            {
                continue;
            }
            found.push(Signature {
                name: name.into(),
                types: serde_json::from_value(info["parameters"].clone())?,
                hash: info["classLoaderHash"].as_str().unwrap_or_default().into(),
                is_static: flags.contains("static"),
            });
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        ensure!(
            !found.is_empty(),
            "没有匹配的 public 方法，请核对类名、加载器与方法名"
        );
        Ok(found)
    }

    /// 列出指定类自身声明的 `public` 非桥接方法，按方法名排序。
    ///
    /// `hash` 为空时可能返回多个类加载器的候选项。没有匹配的方法时返回错误。
    pub fn methods(self, class: &str, hash: &str) -> Result<Vec<Signature>> {
        self.verify()?;
        self.signatures(class, hash, "*")
    }

    /// 用已加载类的第一层实例字段生成 JSON 参数模板，跳过含 `$` 的字段。
    ///
    /// 无法唯一确定参数类或缺少字段信息时返回错误。
    pub fn template(self, ty: &str, hash: &str) -> Result<Value> {
        ensure!(class_name(ty), "请输入完整的参数类型");
        self.verify()?;
        let rows = request(self.port, &format!("sc -d -f{} {ty}", loader_option(hash)?))?;
        let mut matches = rows
            .iter()
            .filter_map(|r| r["classInfo"]["fields"].as_array());
        let fields = matches.next().context("参数类尚未加载或没有字段")?;
        ensure!(
            matches.next().is_none(),
            "有多个同名参数类，请指定 ClassLoader"
        );
        let mut obj = serde_json::Map::new();
        for field in fields {
            if field["static"] == true {
                continue;
            }
            if let (Some(name), Some(t)) = (field["name"].as_str(), field["type"].as_str())
                && !name.contains('$')
            {
                obj.insert(name.into(), sample(t));
            }
        }
        Ok(Value::Object(obj))
    }

    fn resolve_loader(self, draft: &Draft, hash: &str) -> Result<String> {
        self.verify()?;
        let methods = self.signatures(&draft.class, hash, &draft.method)?;
        let loader = verify_signature(&methods, draft, hash)?;
        Ok(if hash.is_empty() { loader } else { hash }.to_owned())
    }

    /// 核验 PID 和方法签名，返回预览与执行共用的加载器哈希和输出方式。
    ///
    /// 空 `hash` 仅在同名方法来自唯一加载器时自动解析。指定的加载器必须匹配。
    /// 启动类加载器返回空哈希，命令省略 `-c`。仅在 `json` 为真时探测序列化库。
    /// 准备失败时业务方法尚未执行。
    pub fn prepare_invocation(
        self,
        draft: &Draft,
        hash: &str,
        json: bool,
    ) -> Result<(String, Output)> {
        let loader = self.resolve_loader(draft, hash)?;
        let output = if json {
            self.probe_output(&loader)?
        } else {
            Output::Text
        };
        Ok((loader, output))
    }

    /// 依次探测 Fastjson、Fastjson2 和 Jackson，返回首个可用的 JSON 输出方式。
    /// 已知目标方法时使用 [`Self::prepare_invocation`]，避免空哈希探测到系统加载器。
    ///
    /// # Errors
    ///
    /// 目标核验失败、探测请求异常或所有探测均未通过时返回错误。此时尚未调用业务方法。
    pub fn detect_output(self, hash: &str) -> Result<Output> {
        self.verify()?;
        self.probe_output(hash)
    }

    fn probe_output(self, hash: &str) -> Result<Output> {
        // 探测可能尝试多个序列化库。每次都用固定值，避免重复执行业务方法。
        for output in [Output::Fastjson, Output::Fastjson2, Output::Jackson] {
            if self.supports(output, hash)? {
                return Ok(output);
            }
        }
        self.verify()?;
        bail!(
            "无法验证 Fastjson、Fastjson2 或 Jackson。请核对 ClassLoader 或选择 TEXT，业务方法未执行"
        )
    }

    /// 用固定字符串检查 `output` 能否返回预期的 JSON 文本。
    ///
    /// 调用方应先核验目标。OGNL 错误或结果不符返回 `Ok(false)`，其他请求错误向上传递。
    pub fn supports(self, output: Output, hash: &str) -> Result<bool> {
        let probe = output.probe(hash)?;
        match value(self.port, &probe) {
            Ok(s) => Ok(s == r#"@String["STUDIO_JSON"]"#),
            Err(e) if e.to_string().to_lowercase().contains("ognl") => Ok(false),
            Err(e) => Err(e.context("检测序列化库失败，业务方法未执行")),
        }
    }

    /// 核验目标和方法签名后，在 JVM 中执行一次调用并返回 Arthas 原文。
    ///
    /// 调用方应先取得用户确认。此操作可能写入业务数据或发送消息。
    ///
    /// # Errors
    ///
    /// 命令构造、PID 或签名核验失败时，业务方法尚未执行。
    /// 命令发出后，超时、断连或序列化失败都可能发生在业务方法执行之后。
    /// 此时应先核实业务状态，切勿自动重试。
    pub fn invoke(self, draft: &Draft, hash: &str, output: Output) -> Result<String> {
        let loader = self.resolve_loader(draft, hash)?;
        let command = draft.command_with(&loader, output)?;
        value(self.port, &command).context("调用未取得正常结果，请核实业务状态，避免重复操作")
    }
}

/// Arthas 返回的方法签名，用于区分重载、调用方式和类加载器。
#[derive(Clone, Debug)]
pub struct Signature {
    /// 不含参数列表的方法名。
    pub name: String,
    /// 按声明顺序排列的 Java 参数类型。
    pub types: Vec<String>,
    /// 声明类的 ClassLoader 哈希，Arthas 未返回该值时为空。
    pub hash: String,
    /// 为 `true` 时只能按静态方法调用。
    pub is_static: bool,
}

fn verify_signature<'a>(methods: &'a [Signature], draft: &Draft, hash: &str) -> Result<&'a str> {
    // 未指定 -c 时要先确定加载器。即使只有一个重载匹配，也不能据此替 JVM 选择同名类。
    if hash.is_empty()
        && let Some(first) = methods.first()
    {
        ensure!(
            methods.iter().all(|m| m.hash == first.hash),
            "同名方法来自多个类加载器，请先选择 ClassLoader Hash，未执行"
        );
    }
    let mut matches = methods.iter().filter(|m| {
        (hash.is_empty() || m.hash.eq_ignore_ascii_case(hash))
            && m.name == draft.method
            && m.types == draft.types
            && m.is_static == (draft.mode == Mode::Static)
    });
    let matched = matches
        .next()
        .context("没有匹配的 public 方法，请核对参数类型、调用方式和 ClassLoader Hash")?;
    ensure!(matches.next().is_none(), "匹配到多个相同签名，未执行");
    // Arthas 4 用字符串 "null" 标记启动类加载器。它与响应缺失哈希字段的情况不同。
    if matched.hash == "null" {
        return Ok("");
    }
    ensure!(
        !matched.hash.is_empty(),
        "Arthas 未返回目标方法的 ClassLoader Hash，未执行"
    );
    loader_option(&matched.hash)?;
    Ok(&matched.hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overloads_require_one_matching_signature_and_loader() {
        let mut d = Draft::example();
        d.method = "options".into();
        d.types.clear();
        let no_args = Signature {
            name: d.method.clone(),
            types: vec![],
            hash: "abc".into(),
            is_static: false,
        };
        let mut methods = vec![
            no_args.clone(),
            Signature {
                types: vec!["java.lang.String".into()],
                ..no_args.clone()
            },
        ];
        assert_eq!(verify_signature(&methods, &d, "").unwrap(), "abc");
        assert_eq!(verify_signature(&methods, &d, "ABC").unwrap(), "abc");
        for hash in ["", "invalid"] {
            let method = Signature {
                hash: hash.into(),
                ..no_args.clone()
            };
            assert!(verify_signature(&[method], &d, "").is_err());
        }
        assert!(verify_signature(&methods, &d, "def").is_err());
        d.mode = Mode::Static;
        assert!(verify_signature(&methods, &d, "abc").is_err());
        d.mode = Mode::Spring;
        d.types = vec!["java.lang.Integer".into()];
        assert!(verify_signature(&methods, &d, "abc").is_err());
        d.types.clear();
        methods[1].hash = "def".into();
        assert!(verify_signature(&methods, &d, "").is_err());
        verify_signature(&methods, &d, "abc").unwrap();
        methods.push(no_args);
        assert!(verify_signature(&methods, &d, "abc").is_err());
    }
}
