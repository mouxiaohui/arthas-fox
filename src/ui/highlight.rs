use arthas_fox::results::NodeKind;
use gpui_kit::{HighlightStyle, component::input::TextDecoration, rgb};
const KEY: u32 = 0x2253af;
const STRING: u32 = 0x087750;
const NUMBER: u32 = 0xb44d10;
const BOOL: u32 = 0x8437b7;
const NULL: u32 = 0x727589;
pub(super) fn color(kind: NodeKind) -> u32 {
    match kind {
        NodeKind::String => STRING,
        NodeKind::Number => NUMBER,
        NodeKind::Bool => BOOL,
        NodeKind::Null => NULL,
        NodeKind::Container => KEY,
    }
}
/// 为格式化后的 JSON 生成 GPUI 高亮范围。输入应保留键的右引号与冒号相邻的格式。
pub(crate) fn highlights(text: &str) -> Vec<TextDecoration> {
    // GPUI 使用 UTF-8 字节偏移。按字符计数会让中文键名之后的高亮位置偏移。
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < bytes.len() {
        let start = i;
        let color = match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 2,
                        b'"' => {
                            i += 1;
                            break;
                        }
                        _ => i += 1,
                    }
                }
                if bytes.get(i) == Some(&b':') {
                    KEY
                } else {
                    STRING
                }
            }
            b'-' | b'0'..=b'9' => {
                while matches!(
                    bytes.get(i),
                    Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                ) {
                    i += 1
                }
                NUMBER
            }
            b't' | b'f' | b'n' => {
                while bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
                    i += 1
                }
                if bytes[start] == b'n' { NULL } else { BOOL }
            }
            _ => {
                i += 1;
                continue;
            }
        };
        if i <= text.len() {
            out.push(TextDecoration::new(
                start..i,
                HighlightStyle {
                    color: Some(rgb(color).into()),
                    ..Default::default()
                },
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::highlights;
    use serde_json::json;
    #[test]
    fn color_ranges_follow_utf8_boundaries() -> anyhow::Result<()> {
        let data = json!({"data":{"list":[{"name":"上\"海","id":-12.5},{"name":"北京","ok":true,"x":null}]}});
        let text = serde_json::to_string_pretty(&data)?;
        let tokens = highlights(&text)
            .into_iter()
            .map(|d| &text[d.range])
            .collect::<Vec<_>>();
        for t in [r#""上\"海""#, "-12.5", "true", "null"] {
            assert!(tokens.contains(&t));
        }
        Ok(())
    }
}
