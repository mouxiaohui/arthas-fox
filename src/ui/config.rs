use super::{
    components::{btn, card, entry, hint, icon, input, label, row, tap},
    theme::{BLUE, GRAY, LINE, WHITE},
};
use crate::app::{Act, Field, MainWindow};
use arthas_fox::invoke::{Mode, class_name};
use gpui_kit::{prelude::FluentBuilder as _, *};

impl MainWindow {
    pub(super) fn config(&self, window: &Window, cx: &Context<Self>) -> Div {
        let tab = self.tab();
        let mut modes = row()
            .flex_none()
            .gap_1()
            .rounded_md()
            .bg(rgb(0xeff3fa))
            .p_1();
        for mode in [Mode::Instance, Mode::Static, Mode::Spring] {
            let selected = tab.mode == mode;
            modes = modes.child(
                tap(cx, mode.label(), Act::Mode(mode))
                    .px_2()
                    .h(px(27.))
                    .rounded_md()
                    .text_color(rgb(if selected { BLUE } else { GRAY }))
                    .when(selected, |d| d.bg(rgb(WHITE)).shadow_xs())
                    .child(mode.label()),
            );
        }
        let toolbar = row()
            .child(modes)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(tab.mode == Mode::Spring, |d| {
                        d.child(input(&tab.bean, self.busy).max_w(px(320.)))
                    }),
            )
            .when(self.pending.is_none(), |d| {
                d.child(btn(cx, "save", "收藏", "star", Act::Save).px_2())
                    .child(btn(cx, "preview", "预览命令", "square-terminal", Act::Preview).px_2())
                    .child(btn(
                        cx,
                        "run",
                        if self.busy {
                            "处理中…"
                        } else {
                            "执行方法"
                        },
                        "play",
                        Act::Invoke,
                    ))
            });
        let method = row()
            .gap_3()
            .child(entry(
                "Java 类",
                row()
                    .flex_1()
                    .min_w_0()
                    .child(self.signature_input(&tab.class, "class-name", false, window, cx))
                    .child(btn(cx, "classes", "查找类", "search", Act::Classes).px_2()),
            ))
            .child(entry(
                "方法名",
                row()
                    .flex_1()
                    .min_w_0()
                    .child(input(&tab.method, self.busy))
                    .child(btn(cx, "methods", "获取方法", "chevron-down", Act::Methods).px_2()),
            ));
        let advanced = advanced_label(tab.advanced, tab.hash.read(cx).value().trim(), tab.depth);
        let types = row()
            .child(entry(
                "参数类型",
                self.signature_input(&tab.types, "type-names", true, window, cx),
            ))
            .child(
                tap(cx, "advanced", Act::ToggleAdvanced)
                    .flex_none()
                    .h(px(32.))
                    .px_2()
                    .gap_1()
                    .rounded_md()
                    .text_color(rgb(if tab.advanced { BLUE } else { GRAY }))
                    .hover(|d| d.bg(rgb(0xeef3ff)))
                    .child(icon("sliders-horizontal"))
                    .tooltip(hint(advanced.clone()))
                    .child(div().max_w(px(236.)).truncate().child(advanced))
                    .child(icon(if tab.advanced {
                        "chevron-up"
                    } else {
                        "chevron-down"
                    })),
            );
        card()
            .flex_none()
            .px_3()
            .py_2()
            .gap_2()
            .child(toolbar)
            .child(method)
            .child(types)
            .when(tab.advanced, |d| {
                let mut depth = row().gap_1().flex_none().child(label("展开层级").mr_1());
                for n in 1..=5 {
                    depth = depth.child(
                        tap(cx, format!("depth-{n}"), Act::Depth(n))
                            .size(px(28.))
                            .justify_center()
                            .rounded_md()
                            .hover(|d| d.bg(rgb(0xeef3ff)))
                            .when(n == tab.depth, |d| {
                                d.bg(rgb(0xe6efff)).text_color(rgb(BLUE))
                            })
                            .child(n.to_string()),
                    );
                }
                d.child(
                    row()
                        .gap_3()
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .pt_2()
                        .child(label("ClassLoader Hash").flex_none())
                        .child(input(&tab.hash, self.busy))
                        .child(depth),
                )
            })
    }

    // 缩写仅用于展示。焦点始终属于原输入框，编辑、复制和调用使用完整类名。
    fn signature_input(
        &self,
        field: &Field,
        id: &'static str,
        types: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let state = field.read(cx);
        let focus = state.focus_handle(cx);
        let full = state.value();
        if focus.is_focused(window)
            || (!types && (!full.contains('.') || full.contains(',')))
            || !full.split(',').all(|name| class_name(name.trim()))
        {
            return input(field, self.busy);
        }
        let mut preview = row()
            .id(id)
            .gap_1()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .h(px(32.))
            .border_1()
            .border_color(rgb(LINE))
            .rounded_md()
            .px_2()
            .tooltip(hint(full.to_string()))
            .when(!self.busy, |d| {
                d.track_focus(&focus)
                    .tab_index(0)
                    .cursor_text()
                    .hover(|d| d.border_color(rgb(BLUE)))
            });
        for name in full.split(',').map(str::trim) {
            preview = preview.child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(types, |d| {
                        d.bg(rgb(0xeef3ff))
                            .rounded_sm()
                            .px_2()
                            .text_color(rgb(BLUE))
                    })
                    .child(name.rsplit('.').next().unwrap_or(name).to_string()),
            );
        }
        div().flex_1().min_w_0().child(preview)
    }
}

fn advanced_label(open: bool, hash: &str, depth: u8) -> String {
    let mut name = String::from("高级配置");
    if !open {
        if !hash.is_empty() {
            name.push_str(&format!(" · {hash}"));
        }
        if depth != 3 {
            name.push_str(&format!(" · {depth} 层"));
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::advanced_label;

    #[test]
    fn collapsed_settings_expose_loader_and_non_default_depth() {
        assert_eq!(advanced_label(false, "", 3), "高级配置");
        assert_eq!(advanced_label(false, "abcd", 5), "高级配置 · abcd · 5 层");
        assert_eq!(advanced_label(true, "abcd", 5), "高级配置");
    }
}
