//! 窗口内的标签管理。固定标签占据列表前段，移动时保留整份编辑和响应状态。

use super::{MainWindow, Pending, read};
use gpui_kit::{App, Context, Window};

#[derive(Clone, Copy)]
pub(crate) enum CloseScope {
    One,
    Others,
    Right,
}

impl CloseScope {
    pub(crate) fn targets(
        self,
        anchor: usize,
        unpinned: std::ops::Range<usize>,
    ) -> impl Iterator<Item = usize> {
        unpinned.filter(move |&index| match self {
            Self::One => index == anchor,
            Self::Others => index != anchor,
            Self::Right => index > anchor,
        })
    }
}

fn move_to<T>(tabs: &mut Vec<T>, active: usize, from: usize, to: usize) -> usize {
    let tab = tabs.remove(from);
    tabs.insert(to, tab);
    if active == from {
        to
    } else if from < active && active <= to {
        active - 1
    } else if to <= active && active < from {
        active + 1
    } else {
        active
    }
}

fn active_after_close(active: usize, removed: usize, remaining: usize) -> usize {
    if removed < active {
        active - 1
    } else {
        active.min(remaining - 1)
    }
}

impl MainWindow {
    pub(super) fn select_tab(&mut self, i: usize) {
        self.active = i;
        if i < self.pinned_count {
            self.pinned_scroll.scroll_to_item(i);
        } else {
            self.tab_scroll.scroll_to_item(i - self.pinned_count);
        }
    }

    pub(super) fn rename_tab(&mut self, i: usize, w: &mut Window, cx: &mut App) {
        self.select_tab(i);
        self.renaming_tab = true;
        let tab = self.tab();
        let name = if tab.name.is_empty() {
            &tab.favorite_alias
        } else {
            &tab.name
        };
        self.tab_name.update(cx, |input, cx| {
            input.set_value(name.clone(), w, cx);
            input.focus(w, cx);
            input.select_all(w, cx);
        });
        self.status = "Enter 确定，Esc 取消，留空恢复收藏别名或方法名".into();
    }

    pub(super) fn finish_tab_name(&mut self, apply: bool, cx: &App) {
        self.renaming_tab = false;
        if apply {
            let name = read(&self.tab_name, cx);
            let tab = self.tab_mut();
            if !tab.name.is_empty() || name != tab.favorite_alias {
                tab.name = name;
            }
            self.status = "已更新标签名称".into();
        } else {
            self.status = "已取消重命名".into();
        }
    }

    pub(super) fn duplicate_tab(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        let copy = self.tabs[i].duplicate(w, cx);
        let next = (i + 1).max(self.pinned_count);
        self.tabs.insert(next, copy);
        self.select_tab(next);
        self.tab().args.update(cx, |editor, cx| editor.focus(w, cx));
        self.status = "已复制请求到独立标签".into();
    }

    pub(super) fn toggle_pin(&mut self, i: usize) {
        let to = if i < self.pinned_count {
            self.pinned_count -= 1;
            self.pinned_count
        } else {
            self.pinned_count += 1;
            self.pinned_count - 1
        };
        let active = move_to(&mut self.tabs, self.active, i, to);
        self.activate_tab(active);
    }

    pub(super) fn move_tab(&mut self, from: usize, to: usize) {
        if (from < self.pinned_count) != (to < self.pinned_count) {
            self.status = "固定标签和普通标签可分别拖动排序".into();
            return;
        }
        let active = move_to(&mut self.tabs, self.active, from, to);
        self.activate_tab(active);
    }

    pub(super) fn request_close(
        &mut self,
        i: usize,
        scope: CloseScope,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let indices: Vec<_> = scope
            .targets(i, self.pinned_count..self.tabs.len())
            .collect();
        // 整批检查完再关闭。取消确认时，未修改的标签也保留。
        if indices.iter().any(|&index| self.tabs[index].modified(cx)) {
            self.pending = Some(Pending::Close(indices));
        } else {
            self.close_tabs(indices, w, cx);
        }
    }

    pub(super) fn close_tabs(
        &mut self,
        indices: Vec<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if indices.len() == self.tabs.len() {
            self.new_tab(w, cx);
        }
        let mut active = self.active;
        for i in indices.into_iter().rev() {
            self.tabs.remove(i);
            active = active_after_close(active, i, self.tabs.len());
        }
        self.activate_tab(active);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_keeps_active_tab_or_selects_a_neighbor() {
        assert_eq!(active_after_close(2, 0, 3), 1);
        assert_eq!(active_after_close(1, 1, 3), 1);
        assert_eq!(active_after_close(3, 3, 3), 2);
        assert_eq!(active_after_close(0, 2, 2), 0);
        // 关闭唯一标签时，先在索引 1 新建标签，再移除索引 0 的旧标签。
        assert_eq!(active_after_close(1, 0, 1), 0);
    }

    #[test]
    fn batch_actions_use_the_clicked_tab_and_never_target_pins() {
        use CloseScope::*;
        assert!(Others.targets(3, 2..6).eq([2, 4, 5]));
        assert!(Right.targets(3, 2..6).eq([4, 5]));
        assert!(Right.targets(0, 2..6).eq(2..6));
        assert!(Others.targets(0, 2..6).eq(2..6));
        assert!(One.targets(1, 2..6).next().is_none());
        assert!(Others.targets(2, 2..3).next().is_none());
        assert!(Right.targets(5, 2..6).next().is_none());
    }

    #[test]
    fn moving_tabs_preserves_the_active_request() {
        for from in 0..4 {
            for to in 0..4 {
                for active in 0..4 {
                    let mut tabs = vec![0, 1, 2, 3];
                    let next = move_to(&mut tabs, active, from, to);
                    assert_eq!(tabs[next], active);
                    assert_eq!(tabs[to], from);
                }
            }
        }
    }
}
