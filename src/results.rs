//! 在本地解析、提取和导出一次调用的结果。
//!
//! [`Response`] 同时保留原文和可选的 JSON 值。解析失败时仍可查看原文，
//! 无需再次执行可能有副作用的业务方法。

use crate::invoke::Output;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use serde_json_path::JsonPath;
use std::{collections::HashSet, path::Path, rc::Rc};

/// 将 JSON 值格式化为带缩进的文本，供编辑器和高亮器使用。
pub fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a JSON value serializes to UTF-8")
}

/// 单次调用的返回内容和来源。切换连接不会改变这份结果的归属。
pub struct Response {
    /// Arthas 返回的文本，保留 `@String[...]` 等类型包装。
    pub raw: String,
    /// 可浏览的 JSON 值。`None` 表示无法还原，`Some(Value::Null)` 表示 JSON 空值。
    pub data: Option<Value>,
    /// 产生结果的 JVM 进程号，可能与当前连接不同。
    pub pid: u32,
    /// 执行时选用的输出方式，切换本地视图不会改写此值。
    pub source: Output,
}

impl Response {
    /// 按执行时的输出方式解析原文。Java 字符串中嵌套的 JSON 对象或数组会继续展开。
    pub fn new(raw: String, pid: u32, source: Output) -> Self {
        let data = decode(&raw, source);
        Self {
            raw,
            data,
            pid,
            source,
        }
    }
}

fn decode(text: &str, source: Output) -> Option<Value> {
    let wrapper = text
        .strip_prefix("@String[")
        .and_then(|s| s.strip_suffix(']'));
    if source == Output::Text {
        if let Some(s) = wrapper {
            return match serde_json::from_str(s) {
                Ok(v @ (Value::Object(_) | Value::Array(_))) => Some(v),
                _ => Some(Value::String(s.to_owned())),
            };
        }
        for ty in [
            "Integer",
            "Long",
            "Double",
            "Float",
            "Boolean",
            "Byte",
            "Short",
            "BigDecimal",
            "BigInteger",
        ] {
            if let Some(s) = text
                .strip_prefix(&format!("@{ty}["))
                .and_then(|s| s.strip_suffix(']'))
            {
                return serde_json::from_str(s).ok();
            }
        }
    }
    let v: Value = serde_json::from_str(wrapper.unwrap_or(text)).ok()?;
    // 只继续解析对象和数组，避免把业务字符串 "123" 或 "null" 改成数字或空值。
    if let Value::String(s) = &v
        && let Ok(inner @ (Value::Object(_) | Value::Array(_))) = serde_json::from_str(s)
    {
        return Some(inner);
    }
    Some(v)
}

/// 在给定 JSON 上执行 JSONPath。单个命中直接返回该值，多个命中按查询顺序组成数组。
///
/// # Errors
///
/// 路径超过 1024 字节、语法无效、没有命中或多项结果累计超过 4 MiB 限制时返回错误。
///
/// # Examples
///
/// ```
/// use arthas_fox::results::extract;
/// use serde_json::json;
///
/// let data = json!({"items": [{"id": 7}, {"id": 9}]});
/// assert_eq!(extract(&data, "$.items[0].id")?, json!(7));
/// assert_eq!(extract(&data, "$.items[*].id")?, json!([7, 9]));
/// assert!(extract(&data, "$.missing").is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn extract(data: &Value, path: &str) -> Result<Value> {
    ensure!(path.len() <= 1024, "JSONPath 过长");
    let query = JsonPath::parse(path).context("JSONPath 无效，例如 $.data.list[0]")?;
    let hits = query.query(data).all();
    ensure!(!hits.is_empty(), "没有匹配节点，原结果已保留");
    if let [v] = hits.as_slice() {
        return Ok((*v).clone());
    }
    // 递归查询可能同时命中父节点和子节点，合并后的结果可能比原响应大得多。
    let mut total = 0;
    let mut values = Vec::new();
    for v in hits {
        total += serde_json::to_vec(v)?.len() + 1;
        ensure!(
            total <= 4 * 1024 * 1024,
            "匹配结果过大，请缩小 JSONPath 范围"
        );
        values.push(v.clone());
    }
    Ok(Value::Array(values))
}

/// 树节点的 JSON 类型，具体颜色由界面决定。
#[derive(Clone, Copy)]
pub enum NodeKind {
    /// 对象或数组，包括没有子项的空容器。
    Container,
    /// JSON 字符串，显示时保留引号。
    String,
    /// JSON 数值，显示时不转为浮点数。
    Number,
    /// 布尔字面量 `true` 或 `false`。
    Bool,
    /// 显式的 JSON `null`，对应一个可见节点。
    Null,
}
impl From<&Value> for NodeKind {
    fn from(value: &Value) -> Self {
        match value {
            Value::String(_) => Self::String,
            Value::Number(_) => Self::Number,
            Value::Bool(_) => Self::Bool,
            Value::Null => Self::Null,
            Value::Array(_) | Value::Object(_) => Self::Container,
        }
    }
}

/// JSON 树中的一行，折叠后仍按完整树中的位置识别节点。
pub struct Node {
    /// 从根节点 `0` 开始的先序编号，包含隐藏的子节点。
    pub id: usize,
    /// 缩进层数，根节点为 `0`。
    pub depth: usize,
    /// 根标记 `$`、转义后的对象键或带方括号的数组下标。
    pub key: String,
    /// 标量文本或容器的子项数量摘要。
    pub value: String,
    /// 用于选择显示样式的类型。
    pub kind: NodeKind,
    /// 仅非空对象和非空数组可展开。
    pub expandable: bool,
    /// 当前节点是否折叠，折叠时只隐藏其后代。
    pub closed: bool,
}

/// 根据同一份 JSON 维护折叠状态和可见行。
#[derive(Default)]
pub struct Tree {
    /// 当前可见行的快照。折叠后应重新获取，旧快照不会随之改变。
    pub rows: Rc<Vec<Node>>,
    closed: HashSet<usize>,
    containers: Vec<usize>,
}
impl Tree {
    /// 为给定 JSON 创建一棵全部展开的树。
    pub fn build(v: &Value) -> Self {
        let mut tree = Self::default();
        tree.refresh(v);
        tree
    }

    /// 更新折叠状态并重建可见行。`v` 应与建树时的 JSON 一致。
    ///
    /// 传入节点编号时只修改该节点。`None` 配合 `close = true` 折叠除根以外的容器，
    /// 配合 `close = false` 展开所有容器。
    pub fn fold(&mut self, v: &Value, id: Option<usize>, close: bool) {
        match id {
            Some(i) if close => {
                self.closed.insert(i);
            }
            Some(i) => {
                self.closed.remove(&i);
            }
            None if close => {
                self.closed = self
                    .containers
                    .iter()
                    .copied()
                    .filter(|i| *i != 0)
                    .collect()
            }
            None => self.closed.clear(),
        }
        self.refresh(v);
    }
    fn refresh(&mut self, v: &Value) {
        let mut rows = Vec::new();
        self.containers.clear();
        self.walk(v, "$".into(), 0, true, &mut 0, &mut rows);
        self.rows = Rc::new(rows);
    }
    fn walk(
        &mut self,
        v: &Value,
        key: String,
        depth: usize,
        visible: bool,
        next: &mut usize,
        rows: &mut Vec<Node>,
    ) {
        let id = *next;
        *next += 1;
        let closed = self.closed.contains(&id);
        let expandable = match v {
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
            _ => false,
        };
        if expandable {
            self.containers.push(id);
        }
        if visible {
            let value = match v {
                Value::Array(a) => format!("[{}]", a.len()),
                Value::Object(o) => format!("{{{} 个字段}}", o.len()),
                _ => v.to_string(),
            };
            rows.push(Node {
                id,
                depth,
                key,
                value,
                kind: v.into(),
                expandable,
                closed,
            });
        }
        // 隐藏的子树仍要参与编号，否则折叠一个分支会改变后续兄弟节点的 ID。
        let show = visible && !closed;
        match v {
            Value::Array(items) => {
                for (i, child) in items.iter().enumerate() {
                    self.walk(child, format!("[{i}]"), depth + 1, show, next, rows)
                }
            }
            Value::Object(items) => {
                for (k, child) in items {
                    self.walk(
                        child,
                        k.escape_debug().to_string(),
                        depth + 1,
                        show,
                        next,
                        rows,
                    )
                }
            }
            _ => {}
        }
    }
}

/// 将当前视图文本写为 UTF-8 文件，按 `json` 选择 `.json` 或 `.txt` 扩展名。
///
/// 显式指定完整文件名时可能覆盖已有文件，调用方应先确认目标路径。
///
/// # Errors
///
/// 扩展名与格式不符、JSON 文本无效、补全扩展名后发现同名文件或写入失败时返回错误。
pub fn export(file: &Path, text: &str, json: bool) -> Result<()> {
    let ext = if json { "json" } else { "txt" };
    let path = if file.extension().is_none() {
        file.with_extension(ext)
    } else {
        file.to_path_buf()
    };
    ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext)),
        "请选择 .{ext} 文件"
    );
    if json {
        serde_json::from_str::<Value>(text).context("当前视图没有有效 JSON")?;
    }
    if path != file {
        ensure!(
            !path.try_exists()?,
            "自动补全的文件名已存在，请输入完整文件名"
        );
    }
    std::fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_types_and_wrapped_strings() {
        let raw = r#"@String[{"a":true,"id":9007199254740993,"name":"A]B"}]"#;
        let v = Response::new(raw.into(), 7, Output::Fastjson);
        assert_eq!(v.raw, raw);
        assert_eq!(v.data.unwrap()["id"], 9007199254740993_i64);
        assert_eq!(
            decode(r#"@String["{\"a\":[1]}"]"#, Output::Jackson),
            Some(json!({"a":[1]}))
        );
        assert_eq!(decode("@String[null]", Output::Text), Some(json!("null")));
        assert_eq!(
            decode("@String[null]", Output::Fastjson2),
            Some(Value::Null)
        );
        assert_eq!(decode("@Long[45]", Output::Text), Some(json!(45)));
        assert!(decode("@Order[id=@Long[45]]", Output::Text).is_none());
        assert!(decode("@String[{...]", Output::Fastjson).is_none());
    }
    #[test]
    fn precision_survives_formatting_and_extraction() -> Result<()> {
        let amount = "12345678901234567890.0012300";
        let id = "184467440737095516161";
        let raw = format!(r#"@String[{{"amount":{amount},"id":{id}}}]"#);
        let data = decode(&raw, Output::Jackson).unwrap();
        assert_eq!(extract(&data, "$.amount")?.to_string(), amount);
        assert_eq!(extract(&data, "$.id")?.to_string(), id);
        assert!(pretty(&data).contains(amount));
        Ok(())
    }
    #[test]
    fn path_and_tree() -> Result<()> {
        let data = json!({"data":{"list":[{"name":"上\"海","id":-12.5},{"name":"北京","ok":true,"x":null}]}});
        assert_eq!(extract(&data, "$.data.list[0]")?, data["data"]["list"][0]);
        assert_eq!(extract(&data, "$..name")?, json!(["上\"海", "北京"]));
        assert!(extract(&data, "$.missing").is_err());
        assert!(extract(&data, "$[").is_err());
        let mut tree = Tree::build(&data);
        let n = tree.rows.len();
        tree.fold(&data, Some(1), true);
        assert_eq!(tree.rows.len(), 2);
        tree.fold(&data, None, false);
        assert_eq!(tree.rows.len(), n);
        Ok(())
    }
    #[test]
    fn export_round_trip() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "arthas-fox-export-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&dir)?;
        for (ext, content) in [("json", r#"{"物流":"上海"}"#), ("txt", "@String[你好]")] {
            let file = dir.join(format!("result.{ext}"));
            export(&file, content, ext == "json")?;
            assert_eq!(std::fs::read_to_string(&file)?, content);
            std::fs::remove_file(file)?;
        }
        std::fs::remove_dir(dir)?;
        Ok(())
    }
}
