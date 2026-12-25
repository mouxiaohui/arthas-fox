use super::{Choice, CloseScope, MainWindow, Section, ViewAction, execution::Invocation};
use anyhow::{Context as _, Result};
use arthas_fox::{
    arthas::Process,
    invoke::{Draft, Mode},
    library::{Edit, Item},
};
use gpui_kit::{Context, Window};

pub(crate) enum Pending {
    Invoke(Invocation),
    Save(Draft),
    Attach(Process),
    Close(Vec<usize>),
    Remove(Item),
}
#[derive(Clone)]
pub(crate) enum Act {
    Scan,
    Connect,
    TogglePort,
    Attach(Process),
    Classes,
    Methods,
    Pick(Choice),
    Mode(Mode),
    ToggleAdvanced,
    Depth(u8),
    Template,
    Format,
    Compact,
    FindArgs,
    LocateError,
    Save,
    Open(Draft, String),
    Remove(Item),
    Move(Item, Item),
    StartEdit(Edit),
    ApplyEdit,
    EndEdit,
    ToggleFolder(String),
    Section(Section),
    Search,
    BackFromSearch,
    Select(usize),
    Close(usize, CloseScope),
    RenameTab(usize),
    ApplyTabName,
    CancelTabName,
    DuplicateTab(usize),
    TogglePin(usize),
    MoveTab(usize, usize),
    Preview,
    View(ViewAction),
    Copy,
    Invoke,
    Confirm,
    Cancel,
    New,
}

impl Act {
    fn begin(&self, busy: bool, pending: &mut Option<Pending>) -> bool {
        if busy {
            return false;
        }
        // 查找和最大化只影响显示，可以保留待确认操作。其他编辑或切换动作会使旧确认失效。
        if !matches!(
            self,
            Act::Confirm
                | Act::FindArgs
                | Act::LocateError
                | Act::View(ViewAction::Find | ViewAction::Maximize)
        ) {
            *pending = None;
        }
        true
    }
}

impl MainWindow {
    pub(crate) fn action(&mut self, action: Act, w: &mut Window, cx: &mut Context<Self>) {
        if !action.begin(self.busy, &mut self.pending) {
            return;
        }
        self.error = false;
        if self.renaming_tab {
            self.finish_tab_name(!matches!(action, Act::CancelTabName), cx);
        }
        let organizational =
            matches!(
                action,
                Act::ApplyEdit | Act::Move(..) | Act::View(_) | Act::Copy
            ) || matches!(self.pending, Some(Pending::Remove(_) | Pending::Save(_)));
        if let Err(e) = self.handle(action, w, cx) {
            if organizational {
                self.error = true;
                self.status = format!("{e:#}");
            } else {
                self.fail(format!("{e:#}"), w, cx)
            }
        }
        cx.notify();
    }
    fn handle(&mut self, action: Act, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        match action {
            Act::Save | Act::Preview | Act::Invoke if self.tab().argument_error.is_some() => {
                self.tab().locate_error(w, cx);
            }
            Act::Scan => {
                self.section = Some(Section::Jvm);
                self.editing = None;
                self.scan(w, cx);
            }
            Act::Connect => self.toggle_connection(w, cx)?,
            Act::TogglePort => self.manual_port = !self.manual_port,
            Act::Attach(process) => self.select_process(process, w, cx),
            Act::Classes => self.search_classes(w, cx)?,
            Act::Methods => self.load_methods(w, cx)?,
            Act::Pick(choice) => self.pick(choice, w, cx)?,
            Act::Mode(m) => self.tab_mut().mode = m,
            Act::ToggleAdvanced => self.tab_mut().advanced = !self.tab().advanced,
            Act::Depth(depth) => self.tab_mut().depth = depth,
            Act::Format | Act::Compact => {
                self.tab()
                    .format_arguments(matches!(action, Act::Compact), w, cx)
            }
            Act::FindArgs => self.tab().args.update(cx, |editor, cx| {
                editor.focus(w, cx);
                editor.open_search(false, cx);
            }),
            Act::LocateError => self.tab().locate_error(w, cx),
            Act::Template => self.populate_template(w, cx)?,
            Act::Save => self.request_save(cx)?,
            Act::Open(draft, alias) => self.open_tab(draft, alias, w, cx),
            Act::Select(index) => self.activate_tab(index),
            Act::Close(index, scope) => self.request_close(index, scope, w, cx),
            Act::RenameTab(index) => self.rename_tab(index, w, cx),
            Act::ApplyTabName | Act::CancelTabName => {}
            Act::DuplicateTab(index) => self.duplicate_tab(index, w, cx),
            Act::TogglePin(index) => self.toggle_pin(index),
            Act::MoveTab(from, to) => self.move_tab(from, to),
            Act::New => self.new_tab(w, cx),
            Act::Section(section) => {
                self.toggle_section(section, w, cx);
                if self.section == Some(Section::Jvm) {
                    self.scan(w, cx);
                }
            }
            Act::BackFromSearch => self.back_from_search(),
            Act::Search => self.start_search(w, cx),
            Act::ToggleFolder(name) => self.toggle_folder(name),
            Act::StartEdit(edit) => self.start_edit(edit, w, cx),
            Act::ApplyEdit => self.apply_edit(cx)?,
            Act::EndEdit => self.editing = None,
            Act::Move(from, to) => self.move_item(from, to)?,
            Act::Remove(item) => {
                self.editing = None;
                self.pending = Some(Pending::Remove(item));
            }
            Act::Preview | Act::Invoke => self.prepare(matches!(action, Act::Invoke), w, cx)?,
            Act::View(action) => self.result_action(action, w, cx)?,
            Act::Copy => self.copy(cx)?,
            Act::Cancel => self.status = "操作已取消".into(),
            Act::Confirm => match self.pending.take().context("没有待确认的操作")? {
                Pending::Close(indices) => self.close_tabs(indices, w, cx),
                Pending::Remove(item) => self.remove_item(item)?,
                Pending::Attach(process) => self.attach(process, w, cx),
                Pending::Save(draft) => self.save_favorite(draft, cx)?,
                Pending::Invoke(request) => self.execute(request, w, cx)?,
            },
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Act, Pending, ViewAction};
    #[test]
    fn busy_rejects_actions_and_only_non_mutating_views_keep_confirmation() {
        let mut pending = Some(Pending::Close(vec![1]));
        for action in [Act::Confirm, Act::Invoke, Act::New, Act::Select(2)] {
            assert!(!action.begin(true, &mut pending));
            assert!(pending.is_some());
        }
        for action in [
            Act::View(ViewAction::Find),
            Act::FindArgs,
            Act::LocateError,
            Act::View(ViewAction::Maximize),
            Act::Confirm,
        ] {
            assert!(action.begin(false, &mut pending));
            assert!(pending.is_some());
        }
        for action in [
            Act::Cancel,
            Act::Compact,
            Act::Format,
            Act::ToggleAdvanced,
            Act::Depth(4),
            Act::Select(1),
            Act::TogglePin(1),
            Act::DuplicateTab(1),
            Act::MoveTab(1, 0),
            Act::RenameTab(1),
            Act::View(ViewAction::Format(false)),
            Act::Connect,
        ] {
            pending = Some(Pending::Close(vec![1]));
            assert!(action.begin(false, &mut pending));
            assert!(pending.is_none());
        }
    }
}
