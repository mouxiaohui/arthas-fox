//! 调用标签只展示签名信息，切换和关闭仍由工作区处理。

use super::{
    components::{col, hint, icon, label, row, tap, tool},
    theme::{BLUE, GRAY, INK, LINE, PANEL, WHITE},
};
use crate::app::{Act, MainWindow};
use arthas_fox::invoke::Draft;
use gpui_kit::{component::Sizable, prelude::FluentBuilder as _, *};

struct TabCaption {
    title: String,
    detail: String,
    tooltip: String,
}

fn short_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn caption(form: &Draft) -> TabCaption {
    let class = short_name(&form.class);
    if form.method.is_empty() {
        return if form.class.is_empty() {
            TabCaption {
                title: "新建调用".into(),
                detail: "待填写类名和方法名".into(),
                tooltip: "新建调用".into(),
            }
        } else {
            TabCaption {
                title: class.into(),
                detail: "待填写方法名".into(),
                tooltip: form.class.clone(),
            }
        };
    }
    let types = if form.types.is_empty() {
        "无参".into()
    } else {
        form.types
            .iter()
            .map(|t| short_name(t))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let (detail, tooltip) = if form.class.is_empty() {
        (types, form.signature())
    } else {
        (
            format!("{class} · {types}"),
            format!("{}.{}", form.class, form.signature()),
        )
    };
    TabCaption {
        title: form.method.clone(),
        detail,
        tooltip,
    }
}

impl MainWindow {
    fn call_tab(&self, i: usize, cx: &Context<Self>) -> Div {
        let selected = i == self.active;
        let name = caption(&self.tabs[i].form(cx));
        let color = if selected { BLUE } else { GRAY };
        let select = tap(cx, format!("tab-{i}"), Act::Select(i))
            .gap(px(6.))
            .flex_1()
            .min_w_0()
            .h_full()
            .px_2()
            .tooltip(hint(name.tooltip))
            .when(self.tabs.len() > 1, |d| {
                d.child(
                    row()
                        .flex_none()
                        .min_w(px(19.))
                        .h(px(19.))
                        .justify_center()
                        .rounded_md()
                        .text_size(px(11.))
                        .text_color(rgb(if selected { WHITE } else { GRAY }))
                        .bg(rgb(if selected { BLUE } else { 0xe5ebf4 }))
                        .child((i + 1).to_string()),
                )
            })
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if selected { BLUE } else { INK }))
                            .child(name.title),
                    )
                    .child(
                        label(name.detail)
                            .truncate()
                            .text_size(px(11.))
                            .line_height(px(16.)),
                    ),
            );
        let close = tap(cx, format!("close-{i}"), Act::Close(i))
            .size(px(22.))
            .justify_center()
            .mr_1()
            .flex_none()
            .text_color(rgb(color))
            .rounded_md()
            .hover(|d| d.bg(rgb(0xffe5e7)).text_color(rgb(0xc73c45)))
            .tooltip(hint("关闭标签".into()))
            .child(icon("close").with_size(px(14.)));
        row()
            .relative()
            .gap_0()
            .w(px(244.))
            .min_w(px(198.))
            .h_full()
            .pt(px(2.))
            .border_r_1()
            .border_color(rgb(LINE))
            .bg(rgb(if selected { WHITE } else { PANEL }))
            .when(!selected, |d| d.hover(|d| d.bg(rgb(0xeaf1ff))))
            .when(selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(2.))
                        .bg(rgb(BLUE)),
                )
            })
            .child(select)
            .child(close)
    }

    pub(super) fn tab_bar(&self, cx: &Context<Self>) -> Div {
        let count = self.tabs.len();
        let strip = row()
            .id("tabs")
            .gap_0()
            .h_full()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(&self.tab_scroll)
            .children((0..count).map(|i| self.call_tab(i, cx)));
        row()
            .flex_none()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(LINE))
            .h(px(45.))
            .gap_0()
            .child(strip)
            .when(count > 1, |d| {
                let prev = self.active.checked_sub(1).unwrap_or(count - 1);
                let next = (self.active + 1) % count;
                d.child(tool(
                    cx,
                    "prev",
                    "chevron-left",
                    "上一个标签",
                    Act::Select(prev),
                ))
                .child(
                    label(format!("{} / {count}", self.active + 1))
                        .text_size(px(12.))
                        .flex_none(),
                )
                .child(tool(
                    cx,
                    "next",
                    "chevron-right",
                    "下一个标签",
                    Act::Select(next),
                ))
            })
            .child(
                tap(cx, "new", Act::New)
                    .flex_none()
                    .gap_1()
                    .mx_1()
                    .px_2()
                    .h(px(28.))
                    .rounded_md()
                    .hover(|d| d.bg(rgb(0xe4ebfa)))
                    .text_color(rgb(BLUE))
                    .child(icon("plus"))
                    .child("新建"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Draft, caption};

    #[test]
    fn caption_shows_short_types_and_keeps_full_signature_for_hover() {
        let mut form = Draft::example();
        form.class = "demo.Outer$Service".into();
        form.method = "find".into();
        form.types = vec!["java.lang.String[]".into(), "long".into()];
        form.args = serde_json::json!(["private", 1]);
        let name = caption(&form);
        assert_eq!(name.title, "find");
        assert_eq!(name.detail, "Outer$Service · String[], long");
        assert_eq!(
            name.tooltip,
            "demo.Outer$Service.find(java.lang.String[], long)"
        );
        form.types.clear();
        assert_eq!(caption(&form).detail, "Outer$Service · 无参");
    }

    #[test]
    fn partial_captions_do_not_show_stray_separators() {
        let mut form = Draft::example();
        form.class.clear();
        form.method.clear();
        form.types.clear();
        assert_eq!(caption(&form).title, "新建调用");
        form.class = "demo.Service".into();
        assert_eq!(caption(&form).title, "Service");
        assert_eq!(caption(&form).tooltip, "demo.Service");
        form.class.clear();
        form.method = "find".into();
        assert_eq!(caption(&form).tooltip, "find()");
    }
}
