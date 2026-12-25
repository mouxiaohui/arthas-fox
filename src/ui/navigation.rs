use super::{
    components::{btn, col, hint, icon, input, label, row, small, tap, title},
    theme::{BLUE, GRAY, LINE, NAV, PANEL, WHITE},
};
use crate::app::{Act, MainWindow, Section};
use arthas_fox::{
    invoke::Draft,
    library::{Edit, Item},
};
use gpui_kit::{
    component::{Sizable, input::Input},
    prelude::FluentBuilder as _,
    *,
};

impl MainWindow {
    pub(super) fn rail(&self, cx: &Context<Self>) -> Div {
        let mut rail = col()
            .bg(rgb(NAV))
            .w(px(60.))
            .flex_none()
            .h_full()
            .pt_2()
            .gap_1()
            .items_center();
        for (section, ic, name) in [
            (Section::Jvm, "cpu", "JVM"),
            (Section::Favorites, "star", "收藏"),
            (Section::History, "calendar", "历史"),
            (Section::Search, "search", "搜索"),
            (Section::Examples, "book-open", "示例"),
        ] {
            let active = self.section == Some(section);
            rail = rail.child(
                tap(cx, section.title(), Act::Section(section))
                    .flex_col()
                    .gap_1()
                    .h(px(60.))
                    .w(px(50.))
                    .justify_center()
                    .rounded_md()
                    .text_size(px(11.))
                    .text_color(rgb(if active { WHITE } else { 0xb3c4df }))
                    .when(active, |d| d.bg(rgb(0x304d80)))
                    .hover(|d| d.bg(rgb(0x263e64)))
                    .child(icon(ic).with_size(px(20.)))
                    .child(name)
                    .tooltip(hint(if active {
                        "收起侧栏".into()
                    } else {
                        section.title().into()
                    })),
            );
        }
        rail
    }
    pub(super) fn sidebar(&self, cx: &Context<Self>) -> Div {
        let section = self.section.unwrap_or(Section::Jvm);
        let mut head = row()
            .px_3()
            .h(px(45.))
            .flex_none()
            .justify_between()
            .child(title(section.title()));
        let mut side = col()
            .size_full()
            .bg(rgb(WHITE))
            .border_r_1()
            .border_color(rgb(LINE));
        let mut list = col()
            .id(format!("list-{}", section.title()))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_2()
            .pb_2()
            .gap_1();
        let mut foot = String::new();
        match section {
            Section::Jvm => {
                let matches = self.filtered_processes(cx);
                let count = if matches.len() == self.processes.len() {
                    matches.len().to_string()
                } else {
                    format!("{} / {}", matches.len(), self.processes.len())
                };
                head = head.child(
                    row().child(label(count)).child(
                        tap(cx, "scan", Act::Scan)
                            .p_1()
                            .child(icon("refresh-cw"))
                            .tooltip(hint("刷新本机进程".into())),
                    ),
                );
                list = list.track_scroll(&self.process_scroll);
                if matches.is_empty() {
                    let message = if !self.processes.is_empty() {
                        "没有匹配的进程"
                    } else if self.busy {
                        "正在扫描…"
                    } else {
                        "暂无可用进程"
                    };
                    list = list.child(label(message).p_2());
                }
                for p in matches {
                    let active = self.target.is_some_and(|t| t.pid == p.pid);
                    let port = self.known_port(p.pid);
                    let (status, color) = if active {
                        ("已连接", 0x0c996d)
                    } else if port.is_some() {
                        ("已挂载", BLUE)
                    } else {
                        ("未连接", GRAY)
                    };
                    let name = p.display_name();
                    list = list.child(
                        tap(cx, format!("proc-{}", p.pid), Act::Attach(p.clone()))
                            .flex_none()
                            .p_2()
                            .gap_2()
                            .rounded_md()
                            .when(active, |d| d.bg(rgb(0xe7f7f1)))
                            .hover(|d| d.bg(rgb(PANEL)))
                            .tooltip(hint(port.map_or_else(
                                || p.name.clone(),
                                |port| format!("{}  ·  127.0.0.1:{port}", p.name),
                            )))
                            .child(div().text_color(rgb(color)).child(icon("cpu")))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        row()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .child(name.to_owned()),
                                            )
                                            .child(
                                                label(status)
                                                    .flex_none()
                                                    .text_color(rgb(color))
                                                    .text_size(px(11.)),
                                            ),
                                    )
                                    .child(label(format!("PID {}", p.pid)).text_size(px(12.))),
                            ),
                    );
                }
                if self.target.is_some() {
                    foot = "点击其他进程即可切换".into();
                }
            }
            Section::Favorites => {
                head = head.child(
                    small(
                        cx,
                        "create-folder".into(),
                        Act::StartEdit(Edit::NewFolder),
                        "＋ 新建目录",
                    )
                    .text_color(rgb(BLUE))
                    .text_size(px(12.)),
                );
                list = self.favorites(list, cx);
                foot = "拖至目录移动收藏，拖至同类条目调整顺序".into();
            }
            Section::History => {
                for i in 0..self.library.history.len() {
                    list = list.child(self.record(Item::History(i), false, false, cx));
                }
                if self.library.history.is_empty() {
                    list = list.child(label("还没有成功的调用").p_2());
                }
                foot = "保留最近 30 个方法签名，不保存实参".into();
            }
            Section::Search => {
                let results = self.search_results(cx);
                head = head.child(label(format!("{} 项", results.len())));
                list = list.track_scroll(&self.result_scroll);
                for (i, item) in results.iter().enumerate() {
                    list = list.child(self.record(*item, true, self.highlight == i, cx));
                }
                if results.is_empty() {
                    list = list.child(label("收藏和历史中没有匹配项").p_2());
                }
                foot = "↑ ↓ 选择   Enter 打开   Esc 返回".into();
            }
            Section::Examples => {
                for (name, draft) in [
                    ("拍拍物流查询", Draft::example()),
                    (
                        "本地回显示例",
                        serde_json::from_str(include_str!("../../examples/demo.json")).unwrap(),
                    ),
                ] {
                    let method = draft.signature();
                    list = list.child(
                        tap(cx, name, Act::Open(draft))
                            .p_2()
                            .rounded_md()
                            .hover(|d| d.bg(rgb(PANEL)))
                            .child(icon("file-text"))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(name)
                                    .child(label(method).text_size(px(11.)).truncate()),
                            ),
                    );
                }
            }
        }
        side = side.child(head);
        if section == Section::Jvm {
            side = side.child(
                div().px_2().pb_2().flex_none().child(
                    Input::new(&self.process_query)
                        .prefix(icon("search"))
                        .cleanable(true),
                ),
            );
        } else if section == Section::Search {
            side = side.child(div().px_3().pb_2().child(Input::new(&self.query)));
        }
        if section == Section::Favorites
            && let Some(op) = self.editing
        {
            let caption = match op {
                Edit::NewFolder => "新建目录",
                Edit::Rename(Item::Favorite(_)) => "收藏别名 · 留空恢复签名",
                _ => "重命名目录",
            };
            side = side.child(
                col()
                    .px_2()
                    .pb_2()
                    .gap_1()
                    .child(label(caption).text_size(px(12.)))
                    .child(
                        row()
                            .gap_1()
                            .child(input(&self.rename, false))
                            .child(
                                tap(cx, "apply-name", Act::ApplyEdit)
                                    .p_1()
                                    .text_color(rgb(BLUE))
                                    .child(icon("check")),
                            )
                            .child(
                                tap(cx, "cancel-name", Act::EndEdit)
                                    .p_1()
                                    .child(icon("close")),
                            ),
                    ),
            );
        }
        side.child(list)
            .when(section == Section::Jvm && self.target.is_none(), |d| {
                d.child(
                    col()
                        .p_2()
                        .flex_none()
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .child(small(
                            cx,
                            "manual-port".into(),
                            Act::TogglePort,
                            if self.manual_port {
                                "收起端口连接"
                            } else {
                                "按已有端口连接…"
                            },
                        ))
                        .when(self.manual_port, |d| {
                            d.child(row().child(input(&self.port, self.busy)).child(btn(
                                cx,
                                "connect-port",
                                "连接",
                                "",
                                Act::Connect,
                            )))
                        }),
                )
            })
            .when(!foot.is_empty(), |d| {
                d.child(
                    label(foot)
                        .text_size(px(11.))
                        .p_3()
                        .flex_none()
                        .border_t_1()
                        .border_color(rgb(LINE)),
                )
            })
    }
    pub(super) fn tab_bar(&self, cx: &Context<Self>) -> Div {
        let mut strip = row()
            .id("tabs")
            .gap_0()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(&self.tab_scroll);
        for (i, tab) in self.tabs.iter().enumerate() {
            let d = tab.form(cx);
            let selected = i == self.active;
            let name = if d.method.is_empty() {
                if d.class.is_empty() {
                    "新建调用".into()
                } else {
                    d.class.rsplit('.').next().unwrap_or("").to_owned()
                }
            } else {
                d.short_signature()
            };
            let full = if d.class.is_empty() {
                name.clone()
            } else {
                format!("{}.{}", d.class, d.signature())
            };
            strip = strip.child(
                row()
                    .gap_0()
                    .h(px(40.))
                    .flex_none()
                    .max_w(px(235.))
                    .bg(rgb(if selected { WHITE } else { PANEL }))
                    .border_t_2()
                    .border_color(rgb(if selected { BLUE } else { PANEL }))
                    .child(
                        tap(cx, format!("tab-{i}"), Act::Select(i))
                            .min_w_0()
                            .h_full()
                            .pl_3()
                            .pr_1()
                            .tooltip(hint(full))
                            .text_color(rgb(if selected { BLUE } else { GRAY }))
                            .child(div().truncate().child(name)),
                    )
                    .child(
                        tap(cx, format!("close-{i}"), Act::Close(i))
                            .p_1()
                            .mr_1()
                            .flex_none()
                            .text_color(rgb(GRAY))
                            .rounded_sm()
                            .hover(|d| d.bg(rgb(0xdde6f6)))
                            .child(icon("close").with_size(px(14.))),
                    ),
            );
        }
        row()
            .flex_none()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(LINE))
            .h(px(41.))
            .gap_0()
            .child(strip)
            .when(self.tabs.len() > 1, |d| {
                d.child(
                    tap(
                        cx,
                        "prev",
                        Act::Select(self.active.checked_sub(1).unwrap_or(self.tabs.len() - 1)),
                    )
                    .p_1()
                    .child(icon("chevron-left")),
                )
                .child(
                    tap(cx, "next", Act::Select((self.active + 1) % self.tabs.len()))
                        .p_1()
                        .child(icon("chevron-right")),
                )
            })
            .child(
                tap(cx, "new", Act::New)
                    .p_2()
                    .pr_3()
                    .text_color(rgb(BLUE))
                    .child(icon("plus"))
                    .child("新建"),
            )
    }
}
