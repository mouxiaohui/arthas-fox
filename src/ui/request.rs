use super::{
    components::{btn, card, col, entry, hint, icon, input, label, row, tap, title},
    theme::{BLUE, GRAY, LINE, PANEL, WHITE},
};
use crate::app::{Act, Choice, MainWindow, Pending};
use arthas_fox::{invoke::Mode, library::Item};
use gpui_kit::{
    component::{
        input::{Input, Textarea},
        resizable::{h_resizable, resizable_panel},
    },
    prelude::FluentBuilder as _,
    *,
};
impl MainWindow {
    pub(super) fn config(&self, cx: &Context<Self>) -> Div {
        let locked = self.busy;
        let mut modes = row().gap_1().rounded_md().bg(rgb(0xeff3fa)).p_1();
        for m in [Mode::Instance, Mode::Static, Mode::Spring] {
            let selected = self.tab().mode == m;
            modes = modes.child(
                tap(cx, m.label(), Act::Mode(m))
                    .px_3()
                    .h(px(27.))
                    .rounded_md()
                    .text_color(rgb(if selected { BLUE } else { GRAY }))
                    .when(selected, |d| d.bg(rgb(WHITE)).shadow_xs())
                    .child(m.label()),
            )
        }
        card()
            .flex_none()
            .p_4()
            .gap_3()
            .child(
                row()
                    .child(modes)
                    .when(self.tab().mode == Mode::Spring, |d| {
                        d.child(input(&self.tab().bean, locked))
                    })
                    .child(div().flex_1())
                    .child(label("展开层级"))
                    .child(btn(
                        cx,
                        "depth",
                        self.tab().depth.to_string(),
                        "",
                        Act::Depth,
                    )),
            )
            .child(
                row()
                    .gap_3()
                    .child(entry(
                        "Java 类",
                        row().child(input(&self.tab().class, locked)).child(btn(
                            cx,
                            "classes",
                            "查找类",
                            "search",
                            Act::Classes,
                        )),
                    ))
                    .child(entry(
                        "方法名",
                        row().child(input(&self.tab().method, locked)).child(btn(
                            cx,
                            "methods",
                            "获取方法",
                            "chevron-down",
                            Act::Methods,
                        )),
                    )),
            )
            .child(
                row()
                    .gap_3()
                    .child(entry("参数类型", input(&self.tab().types, locked)))
                    .child(
                        col()
                            .w(px(164.))
                            .gap_1()
                            .child(label("ClassLoader Hash"))
                            .child(Input::new(&self.tab().hash).disabled(locked)),
                    ),
            )
    }
    pub(super) fn editors(&self, cx: &Context<Self>) -> Div {
        let head = || {
            row()
                .justify_between()
                .h(px(48.))
                .px_3()
                .flex_none()
                .border_b_1()
                .border_color(rgb(LINE))
        };
        let pane = || card().min_w_0().size_full();
        let sheet = || {
            div()
                .flex_1()
                .min_h_0()
                .p_3()
                .font_family("Consolas")
                .text_size(px(14.))
        };
        let left = pane()
            .child(
                head()
                    .child(
                        row().child(title("请求参数")).child(
                            div()
                                .bg(rgb(0xeaf1ff))
                                .text_color(rgb(BLUE))
                                .rounded_sm()
                                .text_size(px(11.))
                                .px_1()
                                .child("JSON"),
                        ),
                    )
                    .child(
                        row()
                            .child(btn(cx, "template", "生成模板", "", Act::Template))
                            .child(btn(cx, "format", "格式化", "", Act::Format)),
                    ),
            )
            .child(
                sheet().child(
                    Textarea::new(&self.tab().args)
                        .appearance(false)
                        .bordered(false)
                        .disabled(self.busy)
                        .h(relative(1.)),
                ),
            )
            .child(
                div()
                    .px_3()
                    .pb_3()
                    .child(label("单个参数直接填写，多个参数用数组，无参填 []")),
            );
        let mut right = pane().child(self.output_head(cx));
        if self.tab().viewer.tree.is_some() {
            right = right.child(self.tree_view(cx));
        } else if self.tab().choices.is_empty() {
            right = right.child(
                sheet().bg(rgb(0xfafcff)).child(
                    Textarea::new(&self.tab().output)
                        .appearance(false)
                        .bordered(false)
                        .readonly(true)
                        .h(relative(1.)),
                ),
            );
        } else {
            let mut rows = col()
                .id("choices")
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .p_2();
            for (i, item) in self.tab().choices.iter().enumerate() {
                let (name, hash) = match item {
                    Choice::Class(n, h) => (n.clone(), h),
                    Choice::Method(m) => (format!("{}({})", m.name, m.types.join(", ")), &m.hash),
                };
                rows = rows.child(
                    tap(cx, format!("pick{i}"), Act::Pick(item.clone()))
                        .p_2()
                        .flex_none()
                        .rounded_md()
                        .hover(|d| d.bg(rgb(PANEL)))
                        .child(
                            col()
                                .min_w_0()
                                .child(div().text_color(rgb(BLUE)).child(name))
                                .child(label(format!("ClassLoader   {hash}"))),
                        ),
                )
            }
            right = right.child(rows)
        }
        div().min_h_0().flex_1().child(
            h_resizable("editors")
                .child(
                    resizable_panel()
                        .visible(!self.tab().viewer.maximized)
                        .size_range(px(306.)..Pixels::MAX)
                        .pr_1()
                        .child(left),
                )
                .child(
                    resizable_panel()
                        .size_range(px(235.)..Pixels::MAX)
                        .pl_1()
                        .child(right),
                ),
        )
    }
    pub(super) fn controls(&self, cx: &Context<Self>) -> Div {
        if let Some(p) = &self.pending {
            let (note, ok) = match p {
                Pending::Close(i) => (
                    format!("关闭第 {} 个标签并放弃未保存的修改？", i + 1),
                    "确认关闭",
                ),
                Pending::Remove(item) => match item {
                    Item::Folder(i) => (
                        format!(
                            "移除目录「{}」？其中的收藏将回到未分组。",
                            self.library.folders[*i]
                        ),
                        "移除目录",
                    ),
                    Item::Favorite(i) => (
                        format!("移除收藏 {}？", self.library.favorites[*i].draft.title()),
                        "移除收藏",
                    ),
                    _ => ("移除这条历史记录？".to_string(), "移除记录"),
                },
                Pending::Attach(t) => (
                    format!(
                        "向 PID {} 挂载 Arthas，HTTP 端口 {}。仅在可信的开发环境使用。",
                        t.pid, t.port
                    ),
                    "确认连接",
                ),
                Pending::Save(d) => (
                    format!(
                        "将 {} 及当前参数明文保存到本机，请先去掉敏感信息。",
                        d.title()
                    ),
                    "确认收藏",
                ),
                Pending::Invoke(request) => (
                    format!(
                        "PID {}  ·  {}  ·  {}  ·  将真实调用方法，可能写库或发消息。",
                        request.target.pid,
                        request.output.label(),
                        request.draft.title()
                    ),
                    "确认执行",
                ),
            };
            return row()
                .flex_none()
                .rounded_md()
                .p_2()
                .bg(rgb(0xfff3da))
                .text_color(rgb(0x925108))
                .child(icon("triangle-alert"))
                .child(
                    div()
                        .id("confirm-note")
                        .min_w_0()
                        .flex_1()
                        .max_h(px(66.))
                        .overflow_y_scroll()
                        .tooltip(hint(note.clone()))
                        .child(note),
                )
                .child(btn(cx, "cancel", "取消", "", Act::Cancel))
                .child(btn(cx, "ok", ok, "check", Act::Confirm));
        }
        row()
            .flex_none()
            .h(px(43.))
            .child(btn(cx, "save", "收藏", "star", Act::Save))
            .child(div().flex_1())
            .child(btn(
                cx,
                "preview",
                "预览命令",
                "square-terminal",
                Act::Preview,
            ))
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
    }
}
