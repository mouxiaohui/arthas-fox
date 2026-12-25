//! 调用标签的标题、就地改名和右键菜单。固定区与普通区独立滚动。

use super::{
    components::{col, hint, icon, input, label, row, tap, tool},
    theme::{BLUE, GRAY, INK, LINE, PANEL, WHITE},
};
use crate::app::{Act, CloseScope, MainWindow};
use arthas_fox::invoke::Draft;
use gpui_kit::{
    component::{
        Sizable,
        menu::{ContextMenuExt, PopupMenuItem},
    },
    prelude::FluentBuilder as _,
    *,
};

#[derive(Clone)]
struct TabDrag(usize, String);

const PINNED_WIDTH: f32 = 182.;

impl Render for TabDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .max_w(px(244.))
            .truncate()
            .rounded_md()
            .bg(rgb(BLUE))
            .text_color(rgb(WHITE))
            .text_size(px(13.))
            .child(self.1.clone())
    }
}

struct TabCaption {
    title: String,
    detail: String,
    tooltip: String,
}

fn short_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn caption(form: &Draft, name: &str, alias: &str) -> TabCaption {
    let mut caption = signature_caption(form);
    let title = if name.is_empty() { alias } else { name };
    if !title.is_empty() {
        if !form.method.is_empty() {
            if form.class.is_empty() {
                caption.detail = form.short_signature();
            } else {
                caption.detail = format!("{}.{}", short_name(&form.class), form.short_signature());
            }
        } else if !form.class.is_empty() {
            caption.detail = short_name(&form.class).into();
        }
        caption.title = title.into();
        caption.tooltip = format!("{title}\n{}", caption.tooltip);
    }
    caption
}

fn signature_caption(form: &Draft) -> TabCaption {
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
    fn call_tab(&self, i: usize, cx: &Context<Self>) -> impl IntoElement {
        let selected = i == self.active;
        let pinned = i < self.pinned_count;
        let tab = &self.tabs[i];
        let name = caption(&tab.form(cx), &tab.name, &tab.favorite_alias);
        let color = if selected { BLUE } else { GRAY };
        let select = row()
            .id(format!("tab-{i}"))
            .cursor_pointer()
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                let action = if e.click_count() == 2 {
                    Act::RenameTab(i)
                } else {
                    Act::Select(i)
                };
                s.action(action, w, cx);
            }))
            .on_drag(TabDrag(i, name.title.clone()), |drag, _, _, cx| {
                cx.new(|_| drag.clone())
            })
            .gap(px(6.))
            .flex_1()
            .min_w_0()
            .h_full()
            .px_2()
            .when(!self.tab_menu_open, |d| d.tooltip(hint(name.tooltip)))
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
        let close = tap(
            cx,
            format!("close-{i}"),
            if pinned {
                Act::TogglePin(i)
            } else {
                Act::Close(i, CloseScope::One)
            },
        )
        .size(px(22.))
        .justify_center()
        .mr_1()
        .flex_none()
        .text_color(rgb(if pinned { BLUE } else { color }))
        .rounded_md()
        .hover(move |d| {
            if pinned {
                d.bg(rgb(0xdde8ff))
            } else {
                d.bg(rgb(0xffe5e7)).text_color(rgb(0xc73c45))
            }
        })
        .when(!self.tab_menu_open, |d| {
            d.tooltip(hint(
                if pinned {
                    "取消固定"
                } else {
                    "关闭标签"
                }
                .into(),
            ))
        })
        .child(icon(if pinned { "pin" } else { "close" }).with_size(px(14.)));
        let editing = selected && self.renaming_tab;
        let owner = cx.weak_entity();
        let busy = self.busy;
        let unpinned = self.pinned_count..self.tabs.len();
        row()
            .id(format!("call-tab-{i}"))
            .relative()
            .gap_0()
            .when(pinned, |d| d.flex_none().w(px(PINNED_WIDTH)))
            .when(!pinned, |d| d.w(px(244.)).min_w(px(198.)))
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
            .drag_over::<TabDrag>(|d, _, _, _| d.bg(rgb(0xcddfff)))
            .on_drop(
                cx.listener(move |s, drag: &TabDrag, w, cx| {
                    s.action(Act::MoveTab(drag.0, i), w, cx)
                }),
            )
            .when(!editing, |d| d.child(select).child(close))
            .when(editing, |d| {
                d.px_1().child(input(&self.tab_name, false)).child(tool(
                    cx,
                    "apply-tab",
                    "check",
                    "确定名称",
                    Act::ApplyTabName,
                ))
            })
            .context_menu(move |menu, _, cx| {
                // GPUI 的普通悬停提示会延迟出现，并绘制在右键菜单上方。
                let popup = cx.entity();
                let _ = owner.update(cx, |s, cx| {
                    s.tab_menu_open = true;
                    cx.subscribe(&popup, |s, _, _: &DismissEvent, cx| {
                        s.tab_menu_open = false;
                        cx.notify();
                    })
                    .detach();
                    cx.notify();
                });
                let empty = |scope: CloseScope| scope.targets(i, unpinned.clone()).next().is_none();
                let item = |label: &'static str, ic, action: Act, disabled| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label)
                        .icon(icon(ic))
                        .disabled(busy || disabled)
                        .on_click(move |_, w, cx| {
                            let _ = owner.update(cx, |s, cx| s.action(action.clone(), w, cx));
                        })
                };
                menu.item(item("重命名", "pencil", Act::RenameTab(i), false))
                    .item(item("复制标签", "copy", Act::DuplicateTab(i), false))
                    .item(if pinned {
                        item("取消固定", "pin-off", Act::TogglePin(i), false)
                    } else {
                        item("固定标签", "pin", Act::TogglePin(i), false)
                    })
                    .separator()
                    .item(item(
                        "关闭其他标签",
                        "square-x",
                        Act::Close(i, CloseScope::Others),
                        empty(CloseScope::Others),
                    ))
                    .item(item(
                        "关闭右侧标签",
                        "chevrons-right",
                        Act::Close(i, CloseScope::Right),
                        empty(CloseScope::Right),
                    ))
            })
            .occlude(true)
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
            .children((self.pinned_count..count).map(|i| self.call_tab(i, cx)));
        let groups = row()
            .gap_0()
            .flex_1()
            .min_w_0()
            .h_full()
            .when(self.pinned_count > 0, |d| {
                d.child(
                    row()
                        .id("pinned-tabs")
                        .gap_0()
                        .h_full()
                        .flex_none()
                        .w(px(PINNED_WIDTH * self.pinned_count as f32))
                        .max_w(relative(if self.pinned_count == count { 1. } else { 0.5 }))
                        .overflow_x_scroll()
                        .track_scroll(&self.pinned_scroll)
                        .children((0..self.pinned_count).map(|i| self.call_tab(i, cx))),
                )
            })
            .child(strip);
        row()
            .flex_none()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(LINE))
            .h(px(45.))
            .gap_0()
            .child(groups)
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
    fn custom_name_overrides_favorite_alias_without_hiding_the_signature() {
        let mut form = Draft::example();
        form.class = "demo.Service".into();
        form.method = "find".into();
        form.types = vec!["java.lang.String".into()];
        let named = caption(&form, "本次测试", "查订单");
        assert_eq!(named.title, "本次测试");
        assert_eq!(named.detail, "Service.find(String)");
        assert_eq!(
            named.tooltip,
            "本次测试\ndemo.Service.find(java.lang.String)"
        );
        assert_eq!(caption(&form, "", "查订单").title, "查订单");
        assert_eq!(caption(&form, "", "").title, "find");
    }

    #[test]
    fn caption_shows_short_types_and_keeps_full_signature_for_hover() {
        let mut form = Draft::example();
        form.class = "demo.Outer$Service".into();
        form.method = "find".into();
        form.types = vec!["java.lang.String[]".into(), "long".into()];
        form.args = serde_json::json!(["private", 1]);
        let name = caption(&form, "", "");
        assert_eq!(name.title, "find");
        assert_eq!(name.detail, "Outer$Service · String[], long");
        assert_eq!(
            name.tooltip,
            "demo.Outer$Service.find(java.lang.String[], long)"
        );
        form.types.clear();
        assert_eq!(caption(&form, "", "").detail, "Outer$Service · 无参");
    }

    #[test]
    fn partial_captions_do_not_show_stray_separators() {
        let mut form = Draft::example();
        form.class.clear();
        form.method.clear();
        form.types.clear();
        assert_eq!(caption(&form, "", "").title, "新建调用");
        form.class = "demo.Service".into();
        assert_eq!(caption(&form, "", "").title, "Service");
        assert_eq!(caption(&form, "", "").tooltip, "demo.Service");
        form.class.clear();
        form.method = "find".into();
        assert_eq!(caption(&form, "", "").tooltip, "find()");
    }
}
