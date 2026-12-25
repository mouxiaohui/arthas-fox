use super::{
    Act, Choice, Field, MainWindow, ViewAction, arguments::ArgumentError, read, viewer::Viewer,
    write,
};
use anyhow::{Context as _, Result};
use arthas_fox::{
    invoke::{Draft, Mode},
    library::Item,
    results::pretty,
};
use gpui_kit::{
    component::input::{EditorState, InputEvent, InputState, TextareaState},
    *,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Jvm,
    Favorites,
    History,
    Search,
    Examples,
}
impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Jvm => "本机 JVM",
            Self::Favorites => "我的收藏",
            Self::History => "历史记录",
            Self::Search => "快速搜索",
            Self::Examples => "示例模板",
        }
    }
}
pub struct Tab {
    pub name: String,
    pub favorite_alias: String,
    pub class: Field,
    pub method: Field,
    pub types: Field,
    pub hash: Field,
    pub(super) auto_hash: Option<String>,
    pub json_path: Field,
    pub bean: Field,
    pub args: Entity<EditorState>,
    pub argument_error: Option<ArgumentError>,
    pub output: Entity<TextareaState>,
    pub viewer: Viewer,
    pub mode: Mode,
    pub depth: u8,
    pub advanced: bool,

    pub choices: Vec<Choice>,
    pub panel: String,
    pub original: Draft,
    _subscriptions: Vec<Subscription>,
}
pub fn field(
    label: &'static str,
    value: String,
    w: &mut Window,
    cx: &mut Context<MainWindow>,
) -> Field {
    cx.new(|cx| {
        InputState::new(w, cx)
            .placeholder(label)
            .default_value(value)
    })
}
impl Tab {
    pub fn new(d: Draft, w: &mut Window, cx: &mut Context<MainWindow>) -> Self {
        let text = pretty(&d.args);
        Self::with_text(d, text, String::new(), w, cx)
    }

    // 复制编辑器原文，保留尚未写完的 JSON 和原有的修改判断基准。响应和自动解析状态不共享。
    pub(super) fn duplicate(&self, w: &mut Window, cx: &mut Context<MainWindow>) -> Self {
        let mut copy = Self::with_text(
            self.form(cx),
            self.args.read(cx).value().to_string(),
            self.specified_hash(cx),
            w,
            cx,
        );
        copy.original = self.original.clone();
        copy.name = self.name.clone();
        copy.favorite_alias = self.favorite_alias.clone();
        copy.advanced = self.advanced;
        copy
    }

    fn with_text(
        d: Draft,
        text: String,
        hash: String,
        w: &mut Window,
        cx: &mut Context<MainWindow>,
    ) -> Self {
        let original = d.clone();
        let mut field = |label, value| field(label, value, w, cx);
        let mut tab = Self {
            name: String::new(),
            favorite_alias: String::new(),
            class: field("类名或完整路径", d.class),
            method: field("方法名", d.method),
            types: field("无参留空，多个类型用英文逗号分隔", d.types.join(", ")),
            hash: field("自动识别", hash),
            auto_hash: None,
            bean: field("Bean 名", d.bean),
            json_path: field("JSONPath · $.data.list[0]", String::new()),
            args: cx.new(|cx| {
                EditorState::new(w, cx)
                    .language("json")
                    .soft_wrap(true)
                    .active_line_only_when_focused(true)
                    .default_value(text)
            }),
            argument_error: None,
            output: cx.new(|cx| {
                TextareaState::new(w, cx)
                    .searchable(true)
                    .placeholder("预览生成的命令，或连接 JVM 查看调用结果。")
            }),
            viewer: Viewer::new(),
            mode: d.mode,
            depth: d.depth,
            advanced: false,

            original,
            choices: vec![],
            panel: "执行结果".into(),
            _subscriptions: Vec::new(),
        };
        let args_subscription = tab.watch_arguments(cx);
        tab._subscriptions.push(args_subscription);
        for f in [&tab.class, &tab.method, &tab.types, &tab.hash] {
            tab._subscriptions
                .push(cx.subscribe_in(f, w, |s, field, e: &InputEvent, w, cx| {
                    if matches!(e, InputEvent::Change) {
                        let tab = s.tab_mut();
                        if field == &tab.types {
                            tab.check_arguments(cx);
                        }
                        if field == &tab.hash && tab.auto_hash.as_deref() != Some(&read(field, cx))
                        {
                            tab.auto_hash = None;
                        }
                        if (field == &tab.class || field == &tab.method)
                            && tab.auto_hash.take().is_some()
                        {
                            write(&tab.hash, "", w, cx);
                        }
                    }
                    if matches!(e, InputEvent::Change | InputEvent::Focus | InputEvent::Blur) {
                        cx.notify()
                    }
                }));
        }
        tab
    }
    // 自动回填只展示本次解析结果。下次查询仍需检查是否出现了新的同名类。
    pub(super) fn specified_hash(&self, cx: &App) -> String {
        if self.auto_hash.is_some() {
            String::new()
        } else {
            read(&self.hash, cx)
        }
    }
    pub fn modified(&self, cx: &App) -> bool {
        self.draft(cx).as_ref().ok() != Some(&self.original) || !self.specified_hash(cx).is_empty()
    }
    pub fn reset_target(&mut self, w: &mut Window, cx: &mut App) {
        self.auto_hash = None;
        write(&self.hash, "", w, cx);
        if !self.choices.is_empty() || self.viewer.preview.is_some() {
            self.show("执行结果", String::new(), w, cx);
        }
    }
    pub fn form(&self, cx: &App) -> Draft {
        let types = read(&self.types, cx);
        Draft {
            version: 1,
            class: read(&self.class, cx),
            method: read(&self.method, cx),
            types: if types.is_empty() {
                vec![]
            } else {
                types.split(',').map(|t| t.trim().to_owned()).collect()
            },
            mode: self.mode,
            bean: if self.mode == Mode::Spring {
                read(&self.bean, cx)
            } else {
                String::new()
            },
            depth: self.depth,
            args: serde_json::Value::Null,
        }
    }
    pub fn draft(&self, cx: &App) -> Result<Draft> {
        Ok(Draft {
            args: serde_json::from_str(self.args.read(cx).value().as_ref())
                .context("参数 JSON 无效")?,
            ..self.form(cx)
        })
    }
    pub fn set_args(&self, v: &serde_json::Value, w: &mut Window, cx: &mut App) {
        self.args
            .update(cx, |a, cx| a.replace_all(pretty(v), w, cx));
    }
    pub fn hide_result(&mut self) {
        self.viewer.hide();
    }
    pub fn show(&mut self, panel: &str, text: String, w: &mut Window, cx: &mut App) {
        self.hide_result();
        self.panel = panel.into();
        self.output.update(cx, |a, cx| {
            a.close_search(cx);
            a.set_decorations(vec![], cx);
            a.set_value(text, w, cx)
        });
        self.choices.clear();
    }
}
impl MainWindow {
    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    pub(super) fn open_tab(
        &mut self,
        draft: Draft,
        alias: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut tab = Tab::new(draft, w, cx);
        tab.favorite_alias = alias;
        self.tabs.push(tab);
        self.select_tab(self.tabs.len() - 1);
        if self.section == Some(Section::Search) {
            self.back_from_search();
            self.tab().args.update(cx, |input, cx| input.focus(w, cx));
        }
        self.status = "已在新标签打开，请核对参数和目标进程".into();
    }
    pub(super) fn activate_tab(&mut self, i: usize) {
        self.select_tab(i);
        self.status = format!("标签 {}  ·  {}", i + 1, self.tab().panel);
    }
    pub(super) fn new_tab(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut draft = Draft::example();
        draft.class.clear();
        draft.method.clear();
        draft.types.clear();
        draft.args = serde_json::json!([]);
        self.open_tab(draft, String::new(), w, cx);
        self.focus_input(&self.tab().class, w, cx);
    }
    pub(super) fn toggle_section(&mut self, section: Section, w: &mut Window, cx: &mut App) {
        self.editing = None;
        if self.section == Some(section) {
            self.section = None;
        } else if section == Section::Search {
            self.start_search(w, cx)
        } else {
            self.section = Some(section)
        }
    }
    pub(super) fn back_from_search(&mut self) {
        self.section = self.before_search.take();
    }
    pub(super) fn start_search(&mut self, w: &mut Window, cx: &mut App) {
        self.editing = None;
        if self.section != Some(Section::Search) {
            self.before_search = self.section;
        }
        self.section = Some(Section::Search);
        self.highlight = 0;
        self.result_scroll.scroll_to_item(0);
        write(&self.query, "", w, cx);
        self.focus_input(&self.query, w, cx);
    }
    pub fn reset_target(&mut self, w: &mut Window, cx: &mut App) {
        for tab in &mut self.tabs {
            tab.reset_target(w, cx)
        }
    }
    pub fn focus_input(&self, f: &Field, w: &mut Window, cx: &mut App) {
        f.update(cx, |s, cx| s.focus(w, cx));
    }
    pub fn search_results(&self, cx: &App) -> Vec<Item> {
        self.library.search(&read(&self.query, cx))
    }
    pub fn open_item(&self, item: Item) -> Act {
        match item {
            Item::Favorite(i) => {
                let favorite = &self.library.favorites[i];
                Act::Open(favorite.draft.clone(), favorite.label.name.clone())
            }
            Item::History(i) => Act::Open(self.library.history[i].clone(), String::new()),
            _ => unreachable!(),
        }
    }
    pub fn setup_keys(&self, cx: &mut Context<Self>) {
        cx.subscribe(&self.tab_name, |s, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Blur) && s.renaming_tab {
                s.finish_tab_name(true, cx);
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&self.process_query, |s, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                s.process_scroll.scroll_to_item(0);
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&self.query, |s, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                s.highlight = 0;
                s.result_scroll.scroll_to_item(0);
                cx.notify();
            }
        })
        .detach();
        let weak = cx.weak_entity();
        cx.intercept_keystrokes(move |e, w, cx| {
            let k = &e.keystroke;
            let key = k.key.as_str();
            if !matches!(key, "p" | "f" | "escape" | "enter" | "up" | "down") {
                return;
            }
            let _ = weak.update(cx, |s, cx| {
                if s.busy || s.tab_menu_open {
                    return;
                }
                let action = if s.renaming_tab && s.tab_name.read(cx).focus_handle(cx).is_focused(w)
                {
                    match key {
                        "enter" => Act::ApplyTabName,
                        "escape" => Act::CancelTabName,
                        _ => return,
                    }
                } else if key == "f" {
                    let args_focused = !s.tab().viewer.maximized
                        && s.tab().args.read(cx).has_selection_focus(w, cx);
                    match (k.modifiers.control, k.modifiers.alt, k.modifiers.shift) {
                        (true, false, false) if args_focused => Act::FindArgs,
                        (true, false, false) => Act::View(ViewAction::Find),
                        (false, true, true) if args_focused => Act::Format,
                        _ => return,
                    }
                } else if s.tab().viewer.is_json()
                    && s.tab().json_path.read(cx).focus_handle(cx).is_focused(w)
                    && key == "enter"
                {
                    Act::View(ViewAction::Apply)
                } else if key == "p"
                    && k.modifiers.control
                    && !k.modifiers.alt
                    && !k.modifiers.shift
                {
                    Act::Search
                } else if s.editing.is_some() && s.rename.read(cx).focus_handle(cx).is_focused(w) {
                    match key {
                        "enter" => Act::ApplyEdit,
                        "escape" => Act::EndEdit,
                        _ => return,
                    }
                } else if s.section == Some(Section::Search)
                    && s.query.read(cx).focus_handle(cx).is_focused(w)
                {
                    match key {
                        "escape" => Act::BackFromSearch,
                        "enter" => {
                            let results = s.search_results(cx);
                            let Some(item) = results.get(s.highlight) else {
                                return;
                            };
                            s.open_item(*item)
                        }
                        "up" | "down" => {
                            let n = s.search_results(cx).len();
                            if n == 0 {
                                return;
                            }
                            s.highlight = if key == "up" {
                                (s.highlight + n - 1) % n
                            } else {
                                (s.highlight + 1) % n
                            };
                            s.result_scroll.scroll_to_item(s.highlight);
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                        _ => return,
                    }
                } else {
                    return;
                };
                cx.stop_propagation();
                s.action(action, w, cx)
            });
        })
        .detach();
    }
}
