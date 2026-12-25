use arthas_fox::results::NodeKind;
use gpui_kit::{HighlightStyle, UnderlineStyle, component::input::TextDecoration, px, rgb};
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
/// 为响应和编辑中的 JSON 生成高亮范围，允许不完整的字符串和键后的空白。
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
                        b'\\' => i = (i + 2).min(bytes.len()),
                        b'"' => {
                            i += 1;
                            break;
                        }
                        _ => i += 1,
                    }
                }
                if bytes[i..].iter().find(|b| !b.is_ascii_whitespace()) == Some(&b':') {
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
        out.push(TextDecoration::new(
            start..i,
            HighlightStyle {
                color: Some(rgb(color).into()),
                ..Default::default()
            },
        ));
    }
    out
}

pub(crate) fn syntax_marker(text: &str, offset: Option<usize>) -> Vec<TextDecoration> {
    let Some(offset) = offset else { return vec![] };
    let Some((start, ch)) = text[offset..]
        .chars()
        .next()
        .map(|c| (offset, c))
        .or_else(|| text.char_indices().next_back())
    else {
        return vec![];
    };
    vec![TextDecoration::new(
        start..start + ch.len_utf8(),
        HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(rgb(0xc73c45).into()),
                wavy: true,
            }),
            ..Default::default()
        },
    )]
}

#[cfg(test)]
mod tests {
    use super::{highlights, syntax_marker};
    use serde_json::json;
    #[test]
    fn marker_stays_on_a_complete_character_at_eof() {
        let text = "1月";
        for at in [1, text.len()] {
            let marker = syntax_marker(text, Some(at));
            assert_eq!(&text[marker[0].range.clone()], "月");
        }
        assert!(syntax_marker("", Some(0)).is_empty());
        assert!(syntax_marker(text, None).is_empty());
    }

    #[test]
    fn editing_allows_whitespace_and_unfinished_escapes() {
        let text = "{\"城市\"  : \"上海\\";
        let tokens = highlights(text);
        assert_eq!(tokens[0].style.color, Some(super::rgb(super::KEY).into()));
        assert_eq!(&text[tokens[1].range.clone()], "\"上海\\");
    }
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
