use super::{
    components::{btn, col, hint, icon, label, row, tap, title},
    theme::{BLUE, GRAY, INK, LINE, PANEL, WHITE},
};
use crate::app::{Act, MainWindow, Section};
use arthas_fox::arthas::Process;
use gpui_kit::{
    component::{
        Sizable,
        input::Input,
        resizable::{h_resizable, resizable_panel},
    },
    prelude::FluentBuilder as _,
    *,
};
impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let connected = self.target.is_some();
        let target = self
            .target
            .map(|t| {
                let name = self
                    .processes
                    .iter()
                    .find(|p| p.pid == t.pid)
                    .map(Process::display_name)
                    .unwrap_or("本机 JVM");
                format!("{name}  ·  PID {}", t.pid)
            })
            .unwrap_or_else(|| "未连接".into());
        let header = row()
            .h(px(48.))
            .flex_none()
            .bg(rgb(WHITE))
            .border_b_1()
            .border_color(rgb(LINE))
            .px_4()
            .gap_3()
            .child(
                row()
                    .flex_none()
                    .child(
                        row()
                            .size(px(30.))
                            .justify_center()
                            .rounded_md()
                            .bg(rgb(BLUE))
                            .text_color(rgb(WHITE))
                            .child(icon("square-terminal").with_size(px(20.))),
                    )
                    .child(title("Arthas Fox").text_size(px(17.))),
            )
            .child(
                tap(cx, "quick-search", Act::Search)
                    .rounded_md()
                    .h(px(32.))
                    .w(px(220.))
                    .px_3()
                    .ml_3()
                    .bg(rgb(PANEL))
                    .text_color(rgb(GRAY))
                    .hover(|d| d.bg(rgb(0xe8eef9)))
                    .child(icon("search"))
                    .child("搜索收藏和历史")
                    .child(div().flex_1())
                    .child(label("Ctrl+P").text_size(px(12.))),
            )
            .child(div().flex_1().min_w_0())
            .child(
                tap(cx, "current-target", Act::Section(Section::Jvm))
                    .min_w_0()
                    .tooltip(hint(target.clone()))
                    .child(
                        div()
                            .size(px(8.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(if connected { 0x19ad87 } else { 0x9ba9bf })),
                    )
                    .child(label(target).truncate()),
            )
            .child(label("127.0.0.1").flex_none())
            .child(
                div()
                    .w(px(76.))
                    .flex_none()
                    .child(Input::new(&self.port).disabled(connected || self.busy)),
            )
            .child(btn(
                cx,
                "connect",
                if connected { "断开" } else { "连接" },
                "",
                Act::Connect,
            ));
        let footer = row()
            .px_5()
            .h(px(29.))
            .flex_none()
            .bg(rgb(WHITE))
            .border_t_1()
            .border_color(rgb(LINE))
            .text_color(rgb(if self.error { 0xc73c45 } else { GRAY }))
            .text_size(px(12.))
            .child(icon(if self.error {
                "circle-alert"
            } else {
                "square-terminal"
            }))
            .child(div().flex_1().truncate().child(self.status.clone()))
            .child(concat!("LOCAL   /   v", env!("CARGO_PKG_VERSION")));
        let work = col().size_full().min_w_0().child(self.tab_bar(cx)).child(
            col()
                .min_h_0()
                .flex_1()
                .p_2()
                .gap_2()
                .when(!self.tab().viewer.maximized, |d| {
                    d.child(self.config(window, cx))
                })
                .when_some(self.pending.as_ref(), |d, pending| {
                    d.child(self.confirmation(pending, cx))
                })
                .child(self.editors(cx)),
        );
        let width = (window.viewport_size().width - px(715.)).clamp(px(218.), px(500.));
        let panels = h_resizable("workspace")
            .child(
                resizable_panel()
                    .size(px(265.))
                    .fixed()
                    .visible(self.section.is_some())
                    .size_range(px(218.)..width)
                    .child(self.sidebar(cx)),
            )
            .child(
                resizable_panel()
                    .size_range(px(640.)..Pixels::MAX)
                    .child(work),
            );
        col()
            .size_full()
            .font_family("Microsoft YaHei UI")
            .text_size(px(13.))
            .text_color(rgb(INK))
            .bg(rgb(PANEL))
            .child(header)
            .child(
                row()
                    .min_h_0()
                    .flex_1()
                    .gap_0()
                    .child(self.rail(cx))
                    .child(div().h_full().min_w_0().flex_1().child(panels)),
            )
            .child(footer)
    }
}
