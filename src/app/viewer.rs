use super::{MainWindow, read, workspace::Tab, write};
use crate::ui::highlight::highlights;
use anyhow::{Context as _, Result, ensure};
use arthas_fox::{
    invoke::Output,
    results::{self, Response, Tree, pretty},
};
use gpui_kit::*;
use serde_json::Value;
use std::{env, path::Path};

#[derive(Clone, Copy)]
pub enum ViewAction {
    Format(bool),
    Restore,
    Maximize,
    Tree,
    Fold(Option<usize>, bool),
    Find,
    Apply,
    Reset,
    Export,
}

pub struct Viewer {
    pub json: bool,
    pub maximized: bool,
    pub response: Option<Response>,
    pub elapsed_ms: u128,
    pub visible: bool,
    pub tree: Option<Tree>,
    pub preview: Option<Output>,
    pub applied: String,
    subset: Option<Value>,
}
impl Viewer {
    pub fn new() -> Self {
        Self {
            json: true,
            maximized: false,
            response: None,
            elapsed_ms: 0,
            visible: false,
            tree: None,
            preview: None,
            applied: String::new(),
            subset: None,
        }
    }
    pub(super) fn hide(&mut self) {
        self.preview = None;
        self.tree = None;
        self.visible = false;
    }

    fn apply_path(&mut self, path: &str) -> Result<()> {
        let root = self
            .response
            .as_ref()
            .and_then(|r| r.data.as_ref())
            .context("没有 JSON 结果")?;
        // 每次都从完整响应查询。提取失败时提前返回，保留上一次成功的路径和结果。
        self.subset = if path.is_empty() || path == "$" {
            None
        } else {
            Some(results::extract(root, path)?)
        };
        self.applied = path.to_owned();
        Ok(())
    }

    fn display_content(&self) -> Option<(u32, String, Option<&Value>)> {
        let response = self.response.as_ref()?;
        let data = self.data().filter(|_| self.json);
        let text = data.map(pretty).unwrap_or_else(|| response.raw.clone());
        Some((response.pid, text, data))
    }

    pub fn data(&self) -> Option<&Value> {
        self.subset
            .as_ref()
            .or_else(|| self.response.as_ref()?.data.as_ref())
    }
    pub fn is_json(&self) -> bool {
        self.visible && self.json && self.data().is_some()
    }
    fn fold(&mut self, id: Option<usize>, closed: bool) {
        if let Some(tree) = &mut self.tree
            && let Some(data) = self
                .subset
                .as_ref()
                .or_else(|| self.response.as_ref()?.data.as_ref())
        {
            tree.fold(data, id, closed)
        }
    }
}
impl Tab {
    pub fn receive(&mut self, response: Response, elapsed_ms: u128, w: &mut Window, cx: &mut App) {
        self.viewer.response = Some(response);
        self.viewer.elapsed_ms = elapsed_ms;
        self.viewer.subset = None;
        self.viewer.applied.clear();
        write(&self.json_path, "", w, cx);
        self.display(w, cx);
    }
    fn display(&mut self, w: &mut Window, cx: &mut App) {
        let Some((pid, text, data)) = self.viewer.display_content() else {
            self.show("执行结果", String::new(), w, cx);
            return;
        };
        let panel = format!("执行结果 · PID {pid}");
        let highlight = data.is_some();
        let tree = if self.viewer.tree.is_some() {
            data.map(Tree::build)
        } else {
            None
        };
        self.show(&panel, text, w, cx);
        self.viewer.visible = true;
        self.viewer.tree = tree;
        if highlight {
            self.output.update(cx, |s, cx| {
                let styles = highlights(s.value().as_ref());
                s.set_decorations(styles, cx);
            })
        }
    }
}

impl MainWindow {
    pub fn result_action(
        &mut self,
        action: ViewAction,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let tab = self.tab_mut();
        match action {
            ViewAction::Format(json) => {
                tab.viewer.json = json;
                if tab.viewer.visible || tab.viewer.preview.is_some() {
                    tab.display(w, cx);
                }
                self.status = if json && tab.viewer.visible && !tab.viewer.is_json() {
                    "现有 TEXT 无法还原为 JSON。下次执行使用 JSON，未重新调用".into()
                } else if json {
                    "已选择 JSON · 未重新调用".into()
                } else {
                    "已选择 TEXT · 显示 Arthas 原始返回，未重新调用".into()
                };
            }
            ViewAction::Restore => {
                tab.display(w, cx);
                self.status = "已返回上次结果，未重新调用".into();
            }
            ViewAction::Maximize => tab.viewer.maximized = !tab.viewer.maximized,
            ViewAction::Tree => {
                if tab.viewer.tree.is_some() {
                    tab.viewer.tree = None;
                } else if let Some(data) = tab.viewer.data() {
                    tab.viewer.tree = Some(Tree::build(data));
                    tab.output.update(cx, |s, cx| s.close_search(cx));
                }
            }
            ViewAction::Fold(id, close) => tab.viewer.fold(id, close),
            ViewAction::Find => {
                ensure!(tab.choices.is_empty(), "请先选择类或方法");
                tab.viewer.tree = None;
                tab.output.update(cx, |s, cx| {
                    s.focus(w, cx);
                    s.open_search(false, cx);
                });
            }
            ViewAction::Apply | ViewAction::Reset => {
                let path = if matches!(action, ViewAction::Reset) {
                    String::new()
                } else {
                    read(&tab.json_path, cx)
                };
                tab.viewer.apply_path(&path)?;
                write(&tab.json_path, path, w, cx);
                tab.display(w, cx);
                self.status = "已更新本地视图，复制和导出使用当前显示的数据".into();
            }
            ViewAction::Export => {
                let json = tab.viewer.is_json();
                ensure!(tab.viewer.visible, "请先取得执行结果");
                let text = tab.output.read(cx).value().to_string();
                let dir = env::var_os("USERPROFILE").context("无法找到用户目录")?;
                let name = if json { "result.json" } else { "result.txt" };
                let save = cx.prompt_for_new_path(Path::new(&dir), Some(name));
                cx.spawn_in(w, async move |this, cx| {
                    let picked = save.await.context("保存对话框已关闭").and_then(|r| r);
                    let result = match picked {
                        Ok(Some(path)) => {
                            cx.background_executor()
                                .spawn(async move {
                                    results::export(&path, &text, json).map(|_| "已导出当前结果")
                                })
                                .await
                        }
                        Ok(None) => Ok("已取消导出"),
                        Err(e) => Err(e),
                    };
                    let _ = this.update_in(cx, |s, _, cx| {
                        s.error = result.is_err();
                        s.status = result
                            .map(String::from)
                            .unwrap_or_else(|e| format!("导出失败：{e:#}"));
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Output, Response, Viewer};

    #[test]
    fn switching_views_uses_cached_result_and_retains_last_valid_path() -> anyhow::Result<()> {
        let raw = r#"@String[{"a":42,"b":17}]"#;
        let mut viewer = Viewer::new();
        viewer.response = Some(Response::new(raw.into(), 123, Output::Fastjson));
        viewer.apply_path("$.a")?;
        assert!(viewer.apply_path("$.missing").is_err());
        assert_eq!(viewer.applied, "$.a");
        assert_eq!(viewer.display_content().unwrap().1, "42");
        viewer.json = false;
        assert_eq!(viewer.display_content().unwrap(), (123, raw.into(), None));
        viewer.json = true;
        viewer.apply_path("$.b")?;
        assert_eq!(viewer.display_content().unwrap().1, "17");
        viewer.apply_path("$")?;
        assert!(viewer.display_content().unwrap().1.contains("\"a\": 42"));
        Ok(())
    }

    #[test]
    fn clearing_preview_preserves_cached_result_and_origin() {
        let mut viewer = Viewer::new();
        viewer.response = Some(Response::new("@Long[1]".into(), 123, Output::Text));
        viewer.preview = Some(Output::Jackson);
        viewer.hide();
        assert!(!viewer.visible);
        assert!(viewer.preview.is_none());
        assert_eq!(viewer.display_content().unwrap().0, 123);
    }
}
