use super::{
    components::{btn, col, hint, icon, label, row, tap, title},
    theme::{GRAY, INK, LINE, PANEL, WHITE},
};
use crate::app::{Act, MainWindow, Section};
use arthas_fox::arthas::Process;
use gpui_kit::{
    component::{
        TitleBar,
        resizable::{h_resizable, resizable_panel},
    },
    prelude::FluentBuilder as _,
    *,
};
use std::sync::{Arc, LazyLock};

static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        include_bytes!("../../assets/arthas-fox.svg").to_vec(),
    ))
});

impl MainWindow {
    fn title_bar(&self, cx: &Context<Self>) -> TitleBar {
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
        // 交互控件用 occlude 隔开标题栏拖动区，空白处保留系统拖动和双击行为。
        TitleBar::new()
            .h(px(48.))
            .pl_4()
            .bg(rgb(WHITE))
            .text_color(rgb(INK))
            .border_color(rgb(LINE))
            .child(
                row()
                    .flex_1()
                    .child(img(LOGO.clone()).size(px(26.)).flex_none())
                    .child(title("Arthas Fox").text_size(px(16.))),
            )
            .child(
                tap(cx, "quick-search", Act::Search)
                    .occlude()
                    .rounded_md()
                    .h(px(32.))
                    .w(px(320.))
                    .flex_none()
                    .px_3()
                    .bg(rgb(PANEL))
                    .text_color(rgb(GRAY))
                    .hover(|d| d.bg(rgb(0xe8eef9)))
                    .child(icon("search"))
                    .child("搜索收藏和历史")
                    .child(div().flex_1())
                    .child(label("Ctrl+P").text_size(px(12.))),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .justify_end()
                    .px_3()
                    .child(
                        tap(cx, "current-target", Act::Section(Section::Jvm))
                            .occlude()
                            .min_w_0()
                            .h(px(32.))
                            .px_2()
                            .rounded_md()
                            .hover(|d| d.bg(rgb(PANEL)))
                            .tooltip(hint(self.target.map_or_else(
                                || "本机 JVM 列表".into(),
                                |t| format!("{target}  ·  127.0.0.1:{}", t.port),
                            )))
                            .child(
                                div()
                                    .size(px(8.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(if connected { 0x19ad87 } else { 0x9ba9bf })),
                            )
                            .child(label(target).truncate()),
                    )
                    .when(connected, |d| {
                        d.child(btn(cx, "connect", "断开", "", Act::Connect).occlude())
                    })
                    .child(div().w(px(1.)).h(px(18.)).flex_none().bg(rgb(LINE))),
            )
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(self.title_bar(cx))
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
