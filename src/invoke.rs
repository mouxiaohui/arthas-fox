//! 桌面编辑器与 IDE 集成共用的调用草稿和命令生成逻辑。
//!
//! 草稿只包含方法与参数。目标进程和 ClassLoader 由当前连接提供，不随草稿保存。
//! 生成的命令包含可还原的参数，请勿写入日志。

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// 一份可序列化的调用草稿。反序列化会拒绝未知字段，生成命令时再校验参数和签名格式。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    /// 协议版本，当前仅接受 `1`。
    pub version: u8,
    /// 声明方法的 Java 全限定类名，内部类使用 `$`。
    pub class: String,
    /// 不带括号和参数列表的方法名。
    pub method: String,
    /// 用于选择重载的参数类型，顺序与 Java 声明一致。
    pub types: Vec<String>,
    /// 无参填 `[]`，单参直接填值，多参按声明顺序填 JSON 数组。
    pub args: Value,
    /// 如何获取方法接收者，省略时使用 [`Mode::Instance`]。
    #[serde(default)]
    pub mode: Mode,
    /// Spring 模式下要查找的 Bean 名称。其他模式忽略此值。
    #[serde(default)]
    pub bean: String,
    /// Arthas `-x` 展开层级，取值 `1..=5`，默认 `3`。
    #[serde(default = "depth")]
    pub depth: u8,
}

fn depth() -> u8 {
    3
}

/// 选择静态调用或实例来源。
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// 仅在堆中恰好有一个目标实例时执行。
    #[default]
    Instance,
    /// 直接调用类的静态方法，无需实例。
    Static,
    /// 从唯一的 `ApplicationContext` 按名称和类型取得 Bean。
    Spring,
}

impl Mode {
    /// 返回调用方式选择器使用的中文标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::Instance => "唯一实例",
            Self::Static => "静态方法",
            Self::Spring => "Spring Bean",
        }
    }
}

/// 检查单段名称是否符合命令生成器接受的字符规则，允许 `_` 和 `$`。
pub fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// 按点号分段校验类名。这里只检查名称格式，不查询 JVM。
pub fn class_name(name: &str) -> bool {
    name.split('.').all(identifier)
}

/// 将不超过 16 位的十六进制哈希转换为 `-c` 选项。
///
/// 空串表示不指定加载器，其余无效输入返回错误。
pub fn loader_option(hash: &str) -> Result<String> {
    if hash.is_empty() {
        return Ok(String::new());
    }
    ensure!(
        hash.len() <= 16 && hash.bytes().all(|c| c.is_ascii_hexdigit()),
        "ClassLoader Hash 应为十六进制"
    );
    Ok(format!(" -c {hash}"))
}

// 同一段文本会经过 Arthas 命令行和 OGNL 两层解析。用 Base64 保留引号、换行和 UTF-8 字节。
fn string_expr(s: &str) -> String {
    let bytes = STANDARD.encode(s.as_bytes());
    format!(r#"new java.lang.String(@java.util.Base64@getDecoder().decode("{bytes}"),"UTF-8")"#)
}

/// 按 Java 类型生成 JSON 占位值。未知类型使用空对象，方便继续填写字段。
pub fn sample(ty: &str) -> Value {
    match ty.trim_start_matches("java.lang.") {
        "boolean" | "Boolean" => json!(false),
        "String" => json!(""),
        "int"
        | "Integer"
        | "Long"
        | "long"
        | "Byte"
        | "byte"
        | "short"
        | "Short"
        | "Double"
        | "double"
        | "Float"
        | "float"
        | "java.math.BigDecimal" => json!(0),
        _ if ty.ends_with("[]") || ty == "java.util.List" => json!([]),
        _ => json!({}),
    }
}

fn primitive_wrapper(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "boolean" => "Boolean",
        "byte" => "Byte",
        "short" => "Short",
        "int" => "Integer",
        "long" => "Long",
        "float" => "Float",
        "double" => "Double",
        "char" => "Character",
        _ => return None,
    })
}

fn expression(ty: &str, val: &Value) -> Result<String> {
    ensure!(
        class_name(ty),
        "类型 {ty} 暂不支持，请用全限定类名，泛型或数组需单独适配"
    );
    let short = ty.strip_prefix("java.lang.").unwrap_or(ty);
    if val.is_null() {
        ensure!(primitive_wrapper(ty).is_none(), "基本类型不能传 null");
        return Ok("null".into());
    }
    let int = || val.as_i64().context("请传整数");
    Ok(match short {
        "String" => string_expr(val.as_str().context("字符串需加双引号")?),
        "boolean" | "Boolean" => val.as_bool().context("请传 true 或 false")?.to_string(),
        "int" | "Integer" => i32::try_from(int()?)?.to_string(),
        "long" | "Long" => format!("{}L", int()?),
        "short" | "Short" => format!("@java.lang.Short@valueOf(\"{}\")", i16::try_from(int()?)?),
        "byte" | "Byte" => format!("@java.lang.Byte@valueOf(\"{}\")", i8::try_from(int()?)?),
        "double" | "Double" => format!("{}D", val.as_f64().context("请传数字")?),
        "float" | "Float" => format!("{}F", val.as_f64().context("请传数字")?),
        "java.math.BigDecimal" => format!(
            "new java.math.BigDecimal({})",
            string_expr(
                val.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| val.to_string())
                    .as_str()
            )
        ),
        "java.util.List" => list_expression(val)?,
        "char" | "Character" | "void" | "java.util.Collection" => {
            bail!("暂不支持参数类型 {ty}")
        }
        _ => {
            ensure!(val.is_object(), "对象参数需要 JSON 对象");
            reject_type_tags(val)?;
            format!(
                "@com.alibaba.fastjson.JSON@parseObject({},@{ty}@class)",
                string_expr(&val.to_string())
            )
        }
    })
}

fn list_expression(value: &Value) -> Result<String> {
    let items = value.as_array().context("列表参数需要 JSON 数组")?;
    let mut elements = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        // 方法签名只含擦除后的 List。小整数保持 Integer，避免 List<Integer> 取值时转型失败。
        let element = match item {
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::String(s) => string_expr(s),
            Value::Number(n) => {
                let n = n
                    .as_i64()
                    .with_context(|| format!("列表第 {} 项需要 64 位有符号整数", index + 1))?;
                // OGNL 先解析绝对值再取负，最小负数的绝对值会溢出。
                match i32::try_from(n) {
                    Ok(i32::MIN) => "@java.lang.Integer@MIN_VALUE".into(),
                    Ok(i) => i.to_string(),
                    Err(_) if n == i64::MIN => "@java.lang.Long@MIN_VALUE".into(),
                    Err(_) => format!("{n}L"),
                }
            }
            _ => bail!("列表第 {} 项不支持对象或嵌套数组", index + 1),
        };
        elements.push(element);
    }
    // 内层 OGNL 列表作为一个实参传入，外层列表由 invokeWithArguments 使用。
    Ok(format!("{{{}}}", elements.join(",")))
}

fn reject_type_tags(value: &Value) -> Result<()> {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                ensure!(k != "@type", "不支持 @type 字段");
                reject_type_tags(v)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                reject_type_tags(item)?
            }
        }
        _ => {}
    }
    Ok(())
}

/// 未找到唯一实例时由表达式返回的标记，客户端据此提示业务方法未执行。
pub const AMBIGUOUS: &str = "STUDIO_EXPECTED_ONE_INSTANCE";

/// 在目标 JVM 中处理返回值的方式，与本地查看格式相互独立。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Output {
    /// 保留 Arthas 原生展开文本。
    Text,
    /// 调用 Fastjson 1.x 的 `JSON.toJSONString`。
    Fastjson,
    /// 通过方法句柄调用 Fastjson2 的静态接口方法。
    Fastjson2,
    /// 新建 Jackson 2 的 `ObjectMapper`，使用默认配置序列化。
    Jackson,
}
impl Output {
    /// 返回结果来源标签，用于区分原生文本和具体的序列化库。
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "TEXT",
            Self::Fastjson => "Fastjson",
            Self::Fastjson2 => "Fastjson2",
            Self::Jackson => "Jackson",
        }
    }
    fn wrap(self, call: String) -> String {
        match self {
            Self::Text => call,
            Self::Fastjson => format!("@com.alibaba.fastjson.JSON@toJSONString({call})"),
            // Arthas 的 OGNL 无法直接调用 Fastjson2 接口上的静态方法。
            Self::Fastjson2 => format!(
                r#"@java.lang.invoke.MethodHandles@publicLookup().unreflect(@com.alibaba.fastjson2.JSON@class.getMethod("toJSONString",@java.lang.Object@class)).invokeWithArguments({{{call}}})"#
            ),
            Self::Jackson => format!(
                "new com.fasterxml.jackson.databind.ObjectMapper().writeValueAsString({call})"
            ),
        }
    }

    /// 构造只序列化固定字符串的探测命令，加载器哈希无效时返回错误。
    pub fn probe(self, hash: &str) -> Result<String> {
        Ok(format!(
            "ognl -x 1{} '{}'",
            loader_option(hash)?,
            self.wrap("\"STUDIO_JSON\"".into())
        ))
    }
}
impl Draft {
    /// 读取编译进程序的拍拍物流查询草稿。
    ///
    /// # Panics
    ///
    /// 内嵌的 `examples/paipai.json` 无法解析为草稿时会 panic。
    pub fn example() -> Self {
        serde_json::from_str(include_str!("../examples/paipai.json")).unwrap()
    }

    /// 拼接方法名和完整参数类型列表，保留重载信息。
    pub fn signature(&self) -> String {
        format!("{}({})", self.method, self.types.join(", "))
    }

    /// 生成标签页用的短签名。不同包的同名类型可能显示成相同的文本。
    pub fn short_signature(&self) -> String {
        let types = self
            .types
            .iter()
            .map(|ty| ty.rsplit('.').next().unwrap_or(ty))
            .collect::<Vec<_>>();
        format!("{}({})", self.method, types.join(", "))
    }

    /// 用类短名和完整方法签名生成标题，不包含实参。
    pub fn title(&self) -> String {
        format!(
            "{}.{}",
            self.class.rsplit('.').next().unwrap_or(""),
            self.signature()
        )
    }

    /// 按参数个数生成空模板，保留调用结构并去掉实际参数。
    ///
    /// # Examples
    ///
    /// ```
    /// use arthas_fox::invoke::Draft;
    /// use serde_json::json;
    ///
    /// let mut draft = Draft::example();
    /// draft.types = vec!["java.lang.String".into()];
    /// assert_eq!(draft.shape(), json!(""));
    /// draft.types.push("int".into());
    /// assert_eq!(draft.shape(), json!(["", 0]));
    /// ```
    pub fn shape(&self) -> Value {
        match self.types.as_slice() {
            [ty] => sample(ty),
            ts => Value::Array(ts.iter().map(|t| sample(t)).collect()),
        }
    }
    fn call(&self, receiver: Option<&str>, inputs: &str) -> String {
        if self.types.is_empty() {
            return match receiver {
                Some(obj) => format!("{obj}.{}()", self.method),
                None => format!("@{}@{}()", self.class, self.method),
            };
        }
        // null 或装箱值不足以让 OGNL 唯一确定重载。先按声明类型锁定方法，再传入实参。
        let types = self
            .types
            .iter()
            .map(|ty| match primitive_wrapper(ty) {
                Some(wrapper) => format!("@java.lang.{wrapper}@TYPE"),
                None => format!("@{ty}@class"),
            })
            .collect::<Vec<_>>()
            .join(",");
        let bind = receiver
            .map(|obj| format!(".bindTo({obj})"))
            .unwrap_or_default();
        format!(
            r#"@java.lang.invoke.MethodHandles@publicLookup().unreflect(@{}@class.getMethod("{}",{types})){bind}.invokeWithArguments({{{inputs}}})"#,
            self.class, self.method
        )
    }

    /// 只校验实参与声明的参数类型，允许编辑器尚未填写类名和方法名。
    /// 参数数量、类型或取值不符合本地调用规则时返回错误。
    pub fn validate_arguments(&self) -> Result<()> {
        self.argument_expressions()?
            .try_for_each(|arg| arg.map(drop))
    }

    fn argument_expressions(&self) -> Result<impl Iterator<Item = Result<String>> + '_> {
        let args = if self.types.len() == 1 {
            std::slice::from_ref(&self.args)
        } else {
            self.args
                .as_array()
                .context("零参数填 []，多个参数填 JSON 数组")?
                .as_slice()
        };
        ensure!(
            self.types.len() == args.len(),
            "方法需要 {} 个参数，当前有 {} 个",
            self.types.len(),
            args.len()
        );
        Ok(self.types.iter().zip(args).enumerate().map(|(i, (ty, v))| {
            expression(ty, v).with_context(|| format!("第 {} 个参数 {ty}", i + 1))
        }))
    }

    /// 使用 [`Output::Text`] 生成离线命令，校验规则见 [`Self::command_with`]。
    pub fn command(&self, hash: &str) -> Result<String> {
        self.command_with(hash, Output::Text)
    }

    /// 校验草稿并生成指定输出方式的 Arthas 命令，不连接 JVM。
    ///
    /// 命令含可还原的实参。生成成功只表示输入通过本地校验，无法证明目标方法存在。
    ///
    /// # Errors
    ///
    /// 版本、名称、展开层级、加载器哈希或参数不合法时返回错误。
    /// Spring 模式还要求非空的 Bean 名称。
    pub fn command_with(&self, hash: &str, output: Output) -> Result<String> {
        ensure!(self.version == 1, "不支持的草稿版本");
        ensure!(
            class_name(&self.class) && identifier(&self.method),
            "类名或方法名无效"
        );
        ensure!((1..=5).contains(&self.depth), "展开层级应为 1 到 5");
        let inputs = self
            .argument_expressions()?
            .collect::<Result<Vec<_>>>()?
            .join(",");
        let opts = format!("-x {}{}", self.depth, loader_option(hash)?);
        let (target, receiver) = match self.mode {
            Mode::Static => {
                return Ok(format!(
                    "ognl {opts} '{}'",
                    output.wrap(self.call(None, &inputs))
                ));
            }
            Mode::Instance => (self.class.as_str(), "instances[0]".to_owned()),
            Mode::Spring => {
                ensure!(!self.bean.trim().is_empty(), "请输入 Spring Bean 名称");
                (
                    "org.springframework.context.ApplicationContext",
                    format!(
                        "instances[0].getBean({},@{}@class)",
                        string_expr(&self.bean),
                        self.class
                    ),
                )
            }
        };
        let call = output.wrap(self.call(Some(&receiver), &inputs));
        Ok(format!(
            r#"vmtool {opts} --action getInstances --className {target} --limit 2 --express 'instances.length == 1 ? {call} : "{AMBIGUOUS}"'"#
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editor_uses_the_invocation_argument_rules() {
        let mut d = Draft::example();
        d.types.clear();
        d.args = json!([]);
        d.validate_arguments().unwrap();
        d.types = vec!["java.util.List".into()];
        d.args = json!([1, 2]);
        d.validate_arguments().unwrap();
        d.types = vec!["int".into(), "java.util.List".into()];
        for args in [json!({}), json!([1]), json!([null, []]), json!([1, [{}]])] {
            d.args = args;
            let error = d.validate_arguments().unwrap_err();
            assert_eq!(
                format!("{error:#}"),
                format!("{:#}", d.command("").unwrap_err())
            );
        }
        assert!(
            d.validate_arguments()
                .unwrap_err()
                .to_string()
                .contains("第 2 个参数")
        );
        d.class.clear();
        d.args = json!([1, [9007199254740993_i64]]);
        d.validate_arguments().unwrap();
    }

    #[test]
    fn example_is_guarded() {
        let c = Draft::example().command("aff012").unwrap();
        assert!(
            c.contains("instances.length == 1")
                && c.contains("parseObject")
                && c.contains("-c aff012")
        );
    }
    #[test]
    fn input_is_data() {
        let mut d = Draft::example();
        d.args = json!({"note":"'\n\"你好; stop"});
        assert_eq!(d.command("").unwrap().matches('\'').count(), 2);
        d.args = json!({"nested":[{"@type":"X"}]});
        assert!(d.command("").is_err());
        d.method = "foo()".into();
        assert!(d.command("").is_err());
        assert!(loader_option(" -x 5").is_err());
    }
    #[test]
    fn list_is_one_argument_after_page_number() {
        let mut d = Draft::example();
        d.method = "getCategoryBrands".into();
        d.types = vec!["java.lang.Integer".into(), "java.util.List".into()];
        d.args = json!([1, [30082]]);
        let command = d.command("").unwrap();
        assert!(command.contains("@java.lang.Integer@class,@java.util.List@class"));
        assert!(command.contains(".invokeWithArguments({1,{30082}})"));
    }
    #[test]
    fn single_list_preserves_values_and_validates_elements() {
        let mut d = Draft::example();
        d.types = vec!["java.util.List".into()];
        d.args = json!([]);
        assert!(
            d.command("")
                .unwrap()
                .contains(".invokeWithArguments({{}})")
        );
        d.args = json!([1, 9007199254740993_i64, true, null, "'你好"]);
        let command = d.command("").unwrap();
        assert!(command.contains("{{1,9007199254740993L,true,null,new java.lang.String("));
        assert_eq!(command.matches('\'').count(), 2);
        assert_eq!(
            list_expression(&json!([i32::MIN, i32::MAX, i64::MIN, i64::MAX])).unwrap(),
            "{@java.lang.Integer@MIN_VALUE,2147483647,@java.lang.Long@MIN_VALUE,9223372036854775807L}"
        );
        d.args = json!(null);
        assert!(
            d.command("")
                .unwrap()
                .contains(".invokeWithArguments({null})")
        );
        d.args = json!(30082);
        assert!(format!("{:#}", d.command("").unwrap_err()).contains("JSON 数组"));
        for invalid in [
            json!({"@type":"X"}),
            json!([1]),
            json!(1.5),
            json!(u64::MAX),
        ] {
            d.args = json!([1, invalid]);
            assert!(format!("{:#}", d.command("").unwrap_err()).contains("第 2 项"));
        }
    }
    #[test]
    fn typed_and_multiple() {
        let mut d = Draft::example();
        d.mode = Mode::Static;
        d.types = vec!["long".into(), "java.lang.Boolean".into()];
        d.args = json!([3000000000_i64, true]);
        let command = d.command("").unwrap();
        assert!(command.contains("@java.lang.Long@TYPE,@java.lang.Boolean@class"));
        assert!(command.contains(".invokeWithArguments({3000000000L,true})"));
        assert!(!command.contains(".bindTo("));
        d.types[0] = "int".into();
        assert!(d.command("").is_err());
        d.args = json!([]);
        assert!(d.command("").is_err());
        d.types.clear();
        assert!(d.command("").unwrap().contains("()"));
    }
}
