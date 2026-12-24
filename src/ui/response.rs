use super::{
    components::{col, hint, icon, input, label, row, tap, title},
    highlight,
    theme::{BLUE, GRAY, LINE, PANEL},
};
use crate::app::{Act, MainWindow, ViewAction, ViewAction::*};
use gpui_kit::{component::Sizable, prelude::FluentBuilder as _, *};

fn tool(
    cx: &Context<MainWindow>,
    id: &'static str,
    ic: &'static str,
    tip: &'static str,
    act: Act,
) -> Stateful<Div> {
    tap(cx, id, act)
        .size(px(28.))
        .flex_none()
        .justify_center()
        .rounded_md()
        .text_color(rgb(GRAY))
        .hover(|d| d.bg(rgb(0xeaf1ff)).text_color(rgb(BLUE)))
        .tooltip(hint(tip.into()))
        .child(icon(ic))
}
fn option(
    cx: &Context<MainWindow>,
    name: &'static str,
    on: bool,
    act: ViewAction,
) -> Stateful<Div> {
    tap(cx, name, Act::View(act))
        .h(px(26.))
        .px_2()
        .flex_none()
        .rounded_md()
        .text_size(px(12.))
        .text_color(rgb(if on { BLUE } else { GRAY }))
        .when(on, |d| {
            d.bg(rgb(0xe6efff)).font_weight(FontWeight::SEMIBOLD)
        })
        .hover(|d| d.bg(rgb(0xeef3ff)))
        .child(name)
}
impl MainWindow {
    pub(super) fn output_head(&self, cx: &Context<Self>) -> Div {
        let tab = self.tab();
        let v = &tab.viewer;
        let mut bar = col().flex_none();
        let line = || {
            row()
                .flex_none()
                .px_2()
                .gap_1()
                .h(px(41.))
                .border_b_1()
                .border_color(rgb(LINE))
        };
        bar = bar.child(
            line()
                .child(
                    title(tab.panel.clone())
                        .id("panel-title")
                        .tooltip(hint(if v.visible {
                            format!("{} · 总耗时 {} ms", tab.panel, v.elapsed_ms)
                        } else {
                            tab.panel.clone()
                        }))
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_size(px(14.)),
                )
                .when(v.visible, |d| {
                    d.child(
                        label(format!("{} ms", v.elapsed_ms))
                            .text_size(px(12.))
                            .flex_none(),
                    )
                })
                .when(tab.choices.is_empty(), |d| {
                    d.child(tool(
                        cx,
                        "find-result",
                        "search",
                        "查找结果  Ctrl+F",
                        Act::View(Find),
                    ))
                    .child(tool(
                        cx,
                        "copy",
                        "copy",
                        "复制当前内容",
                        Act::Copy,
                    ))
                })
                .when(v.visible, |d| {
                    d.child(tool(
                        cx,
                        "export",
                        "file-text",
                        if v.is_json() {
                            "导出 .json"
                        } else {
                            "导出 .txt"
                        },
                        Act::View(Export),
                    ))
                })
                .child(tool(
                    cx,
                    "maximize",
                    if v.maximized { "minimize" } else { "maximize" },
                    if v.maximized {
                        "还原结果区"
                    } else {
                        "最大化结果区"
                    },
                    Act::View(Maximize),
                )),
        );
        if tab.choices.is_empty() {
            bar = bar.child(
                line()
                    .h(px(34.))
                    .child(option(cx, "TEXT", !v.json, Format(false)))
                    .child(option(cx, "JSON", v.json, Format(true)))
                    .when(v.is_json(), |d| {
                        d.child(option(cx, "树形", v.tree.is_some(), Tree))
                    })
                    .child(div().flex_1().min_w_0())
                    .when(v.tree.is_some(), |d| {
                        d.child(tool(
                            cx,
                            "collapse-all",
                            "folder-closed",
                            "折叠子节点",
                            Act::View(Fold(None, true)),
                        ))
                        .child(tool(
                            cx,
                            "expand-all",
                            "folder-open",
                            "全部展开",
                            Act::View(Fold(None, false)),
                        ))
                    })
                    .when(!v.visible && v.response.is_some(), |d| {
                        d.child(option(cx, "上次结果", false, Restore))
                    })
                    .when(v.visible && v.tree.is_none(), |d| {
                        d.child(
                            label(v.response.as_ref().unwrap().source.label())
                                .text_size(px(11.))
                                .truncate(),
                        )
                    }),
            );
            if v.is_json() {
                bar = bar.child(
                    line()
                        .child(input(&tab.json_path, self.busy))
                        .child(tool(
                            cx,
                            "path-apply",
                            "check",
                            "提取 JSONPath · Enter",
                            Act::View(Apply),
                        ))
                        .child(tool(
                            cx,
                            "path-reset",
                            "undo",
                            "还原完整结果",
                            Act::View(Reset),
                        )),
                );
                if !v.applied.is_empty() && v.applied != "$" {
                    bar = bar.child(
                        label(format!("当前提取  {}", v.applied))
                            .px_3()
                            .py_1()
                            .text_size(px(11.))
                            .text_color(rgb(BLUE))
                            .truncate(),
                    );
                }
            } else if v.json && v.visible {
                bar = bar.child(
                    label("无法解析为 JSON，当前保留原文。未重新调用。")
                        .text_color(rgb(0x99590a))
                        .bg(rgb(0xfff4d9))
                        .p_2()
                        .text_size(px(12.)),
                );
            }
        }
        bar
    }
    pub(super) fn tree_view(&self, cx: &Context<Self>) -> Div {
        let rows = self.tab().viewer.tree.as_ref().unwrap().rows.clone();
        let weak = cx.weak_entity();
        let widest = rows
            .iter()
            .enumerate()
            .max_by_key(|(_, r)| r.depth * 2 + r.key.len() + r.value.len())
            .map(|(i, _)| i);
        div().min_h_0().flex_1().py_2().child(
            uniform_list("tree", rows.len(), move |range, _, _| {
                range
                    .map(|i| {
                        let r = &rows[i];
                        let mut line = row()
                            .h(px(26.))
                            .pl(px(6. + r.depth as f32 * 15.))
                            .pr_3()
                            .gap_1()
                            .font_family("Consolas")
                            .text_size(px(14.))
                            .whitespace_nowrap();
                        if r.expandable {
                            let closed = r.closed;
                            line = line.child(
                                icon(if closed {
                                    "chevron-right"
                                } else {
                                    "chevron-down"
                                })
                                .with_size(px(14.)),
                            );
                        } else {
                            line = line.child(div().w(px(14.)).flex_none());
                        }
                        let id = r.id;
                        let closed = r.closed;
                        let weak = weak.clone();
                        line.child(div().text_color(rgb(BLUE)).child(r.key.clone()))
                            .child(label(":"))
                            .child(
                                div()
                                    .text_color(rgb(highlight::color(r.kind)))
                                    .child(r.value.clone()),
                            )
                            .id(("node", id))
                            .when(r.expandable, |d| {
                                d.cursor_pointer().hover(|s| s.bg(rgb(PANEL))).on_click(
                                    move |_, w, cx| {
                                        let _ = weak.update(cx, |s, cx| {
                                            s.action(Act::View(Fold(Some(id), !closed)), w, cx)
                                        });
                                    },
                                )
                            })
                    })
                    .collect()
            })
            .with_width_from_item(widest)
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .size_full(),
        )
    }
}
