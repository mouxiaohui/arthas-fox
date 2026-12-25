//! 管理窗口生命周期、共享状态和后台任务。后台任务完成后回到窗口上下文更新界面。

mod actions;
mod arguments;
mod connection;
mod discovery;
mod execution;
mod favorites;
mod tabs;
mod viewer;
mod workspace;

pub(crate) use actions::{Act, Pending};
use anyhow::{Context as _, Result};
use arthas_fox::{
    arthas::{Process, Signature, Target},
    invoke::Draft,
    library::{self, Edit, Library},
};
use connection::KnownPorts;
use gpui_kit::{
    component::{Theme, ThemeMode, TitleBar, input::InputState},
    *,
};
use std::{env, path::Path};
pub(crate) use tabs::CloseScope;
pub(crate) use viewer::ViewAction;
pub(crate) use workspace::Section;
use workspace::{Tab, field};
pub(crate) type Field = Entity<InputState>;
fn read(f: &Field, cx: &App) -> String {
    f.read(cx).value().trim().to_string()
}
fn write(f: &Field, s: impl Into<String>, w: &mut Window, cx: &mut App) {
    f.update(cx, |state, cx| state.set_value(s.into(), w, cx));
}
pub(crate) struct MainWindow {
    pub(crate) port: Field,
    pub(crate) manual_port: bool,
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: usize,
    pub(crate) pinned_count: usize,
    pub(crate) pinned_scroll: ScrollHandle,
    pub(crate) tab_scroll: ScrollHandle,
    pub(crate) tab_name: Field,
    pub(crate) renaming_tab: bool,
    pub(crate) tab_menu_open: bool,
    pub(crate) section: Option<Section>,
    before_search: Option<Section>,
    pub(crate) query: Field,
    pub(crate) highlight: usize,
    pub(crate) result_scroll: ScrollHandle,
    pub(crate) rename: Field,
    pub(crate) editing: Option<Edit>,
    pub(crate) collapsed: std::collections::HashSet<String>,
    pub(crate) target: Option<Target>,
    pub(crate) processes: Vec<Process>,
    pub(crate) process_query: Field,
    pub(crate) process_scroll: ScrollHandle,
    known_ports: KnownPorts,
    pub(crate) library: Library,
    read_only: bool,
    pub(crate) busy: bool,
    pub(crate) status: String,
    pub(crate) error: bool,
    pub(crate) pending: Option<Pending>,
}
#[derive(Clone)]
pub(crate) enum Choice {
    Class(String, String),
    Method(Signature),
}
impl MainWindow {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut args = env::args_os().skip(1);
        let imported = match args.next() {
            None => Ok(Draft::example()),
            Some(flag) if flag == "--open" => args
                .next()
                .context("缺少 JSON 文件路径")
                .and_then(|p| library::import(Path::new(&p))),
            _ => Err(anyhow::anyhow!("仅支持 --open 文件路径")),
        };
        let d = imported
            .as_ref()
            .cloned()
            .unwrap_or_else(|_| Draft::example());
        let lib = Library::load();
        let mut s = Self {
            port: field("HTTP 端口", String::new(), w, cx),
            manual_port: false,
            tabs: vec![Tab::new(d, w, cx)],
            active: 0,
            pinned_count: 0,
            pinned_scroll: ScrollHandle::new(),
            tab_scroll: ScrollHandle::new(),
            tab_name: field("留空恢复默认名称", String::new(), w, cx),
            renaming_tab: false,
            tab_menu_open: false,
            section: Some(Section::Jvm),
            before_search: None,
            query: field("搜索类、方法、别名或目录", String::new(), w, cx),
            highlight: 0,
            result_scroll: ScrollHandle::new(),
            rename: field("输入名称", String::new(), w, cx),
            editing: None,
            collapsed: Default::default(),
            target: None,
            processes: vec![],
            process_query: field("搜索进程名或 PID", String::new(), w, cx),
            process_scroll: ScrollHandle::new(),
            known_ports: KnownPorts::default(),
            read_only: lib.is_err(),
            library: lib.as_ref().cloned().unwrap_or_default(),
            busy: false,
            status: String::new(),
            error: false,
            pending: None,
        };
        s.setup_keys(cx);
        if let Err(e) = imported {
            s.fail(format!("导入失败：{e:#}"), w, cx)
        } else if let Err(e) = lib {
            s.fail(format!("收藏加载失败，本次只读：{e:#}"), w, cx)
        } else {
            s.scan(w, cx)
        }
        s
    }
    fn fail(&mut self, e: String, w: &mut Window, cx: &mut App) {
        self.error = true;
        self.status = e.lines().next().unwrap_or("操作失败").to_string();
        self.tab_mut().show("操作提示", e, w, cx);
    }
    fn run<T: Send + 'static>(
        &mut self,
        label: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) -> Result<()> + 'static,
    ) {
        self.busy = true;
        self.status = label.into();
        self.error = false;
        let task = cx.background_executor().spawn(async move { job() });
        cx.spawn_in(w, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                if let Err(e) = result.and_then(|v| done(s, v, w, cx)) {
                    s.fail(format!("{e:#}"), w, cx)
                }
                cx.notify();
            });
        })
        .detach();
    }
}
pub(crate) fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Light, None, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Arthas Fox".into()),
                        ..TitleBar::title_bar_options()
                    }),
                    window_min_size: Some(size(px(990.), px(665.))),
                    ..TitleBar::window_options()
                },
                cx,
                |w, cx| cx.new(|cx| MainWindow::new(w, cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
