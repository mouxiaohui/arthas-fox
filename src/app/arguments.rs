//! 每个标签独立维护请求参数的高亮和本地诊断，不改写右侧结果。

use super::{MainWindow, Pending, workspace::Tab};
use crate::ui::highlight::{highlights, syntax_marker};
use arthas_fox::{invoke::Draft, results::pretty};
use gpui_kit::{App, Context, Subscription, Window, component::input::InputEvent};
use serde_json::Value;

pub(crate) struct ArgumentError {
    pub message: String,
    pub offset: Option<usize>,
}

impl ArgumentError {
    fn syntax(text: &str, error: &serde_json::Error) -> Self {
        // serde_json 的列号按字节计算。界面显示字符列，GPUI 选区仍使用 UTF-8 字节。
        let line = error.line().max(1);
        let start = text
            .split_inclusive('\n')
            .take(line - 1)
            .map(str::len)
            .sum::<usize>();
        let offset = if error.is_eof() {
            text.len()
        } else {
            text.floor_char_boundary(start + error.column().saturating_sub(1))
        };
        let column = text[start..offset].chars().count() + 1;
        let raw = error.to_string();
        let reason = match raw.split(" at line ").next().unwrap_or_default() {
            _ if text.trim().is_empty() => "请输入 JSON",
            _ if error.is_eof() => "JSON 未写完整",
            "trailing comma" => "请移除末尾多余的逗号",
            "expected value" => "缺少有效的 JSON 值",
            "key must be a string" => "字段名需要双引号",
            "expected `:`" => "字段名后缺少冒号",
            "expected `,` or `}`" => "缺少逗号或右花括号",
            "expected `,` or `]`" => "缺少逗号或右方括号",
            "trailing characters" => "JSON 末尾有多余内容",
            "invalid escape" => "无效的转义字符",
            other => other,
        };
        Self {
            message: format!("第 {line} 行，第 {column} 列 · {reason}"),
            offset: Some(offset),
        }
    }
}

fn diagnose(mut form: Draft, text: &str) -> Option<ArgumentError> {
    match serde_json::from_str(text) {
        Ok(value) => form.args = value,
        Err(error) => return Some(ArgumentError::syntax(text, &error)),
    }
    form.validate_arguments().err().map(|error| ArgumentError {
        message: format!("{error:#}"),
        offset: None,
    })
}

impl Tab {
    pub(super) fn watch_arguments(&mut self, cx: &mut Context<MainWindow>) -> Subscription {
        let text = self.args.read(cx).value();
        self.argument_error = diagnose(self.form(cx), &text);
        let (colors, marker) = self.args.update(cx, |editor, cx| {
            let colors = editor.create_decorations_collection(highlights(&text), cx);
            // 复制的标签一打开就可能含有未完成的 JSON。
            let marker = editor
                .create_decorations_collection(syntax_marker(&text, self.syntax_offset()), cx);
            (colors, marker)
        });
        cx.subscribe(&self.args, move |s, editor, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            let Some(tab) = s.tabs.iter_mut().find(|t| t.args == editor) else {
                return;
            };
            let text = editor.read(cx).value();
            colors.set(highlights(&text), cx);
            tab.argument_error = diagnose(tab.form(cx), &text);
            marker.set(syntax_marker(&text, tab.syntax_offset()), cx);
            if editor == s.tab().args
                && matches!(s.pending, Some(Pending::Invoke(_) | Pending::Save(_)))
            {
                s.pending = None;
            }
            cx.notify();
        })
    }

    pub(super) fn check_arguments(&mut self, cx: &App) {
        self.argument_error = diagnose(self.form(cx), &self.args.read(cx).value());
    }

    fn syntax_offset(&self) -> Option<usize> {
        self.argument_error.as_ref().and_then(|e| e.offset)
    }

    pub(super) fn locate_error(&self, w: &mut Window, cx: &mut App) {
        self.args.update(cx, |editor, cx| {
            if let Some(offset) = self.syntax_offset() {
                editor.set_selected_range(offset..offset, cx);
            }
            editor.focus(w, cx);
        });
    }

    pub(super) fn format_arguments(&self, compact: bool, w: &mut Window, cx: &mut App) {
        let text = self.args.read(cx).value();
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            self.locate_error(w, cx);
            return;
        };
        let formatted = if compact {
            value.to_string()
        } else {
            pretty(&value)
        };
        self.args.update(cx, |editor, cx| {
            if text.as_ref() != formatted {
                editor.replace_all(formatted, w, cx);
            }
            editor.focus(w, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syntax_positions_use_character_columns_and_byte_offsets() {
        let text = "{\n  \"城市🌏\": }";
        let issue = diagnose(Draft::example(), text).unwrap();
        assert_eq!(issue.offset, text.find('}'));
        assert!(
            issue.message.contains("第 2 行，第 10 列"),
            "{}",
            issue.message
        );
        for unfinished in ["", "{\n", "{\"城市\": \"北京"] {
            let issue = diagnose(Draft::example(), unfinished).unwrap();
            assert_eq!(issue.offset, Some(unfinished.len()));
        }
    }

    #[test]
    fn valid_json_can_still_have_an_argument_error() {
        let mut draft = Draft::example();
        draft.types = vec!["long".into(), "boolean".into()];
        let issue = diagnose(draft.clone(), "[1, 2]").unwrap();
        assert_eq!(issue.offset, None);
        assert!(issue.message.contains("第 2 个参数"));
        assert!(diagnose(draft, "[9007199254740993, true]").is_none());
    }
}
