use super::{MainWindow, Pending, Section, read, write};
use anyhow::{Result, ensure};
use arthas_fox::{
    invoke::Draft,
    library::{Edit, Item, Library},
};
use gpui_kit::{App, Window};

impl MainWindow {
    pub(super) fn save(&mut self, mut library: Library) -> Result<()> {
        ensure!(!self.read_only, "收藏库只读，请检查 library.json");
        library.save()?;
        self.library = library;
        Ok(())
    }
    pub(super) fn request_save(&mut self, cx: &App) -> Result<()> {
        let draft = self.tab().draft(cx)?;
        draft.command("")?;
        self.pending = Some(Pending::Save(draft));
        Ok(())
    }
    pub(super) fn save_favorite(&mut self, draft: Draft, cx: &App) -> Result<()> {
        ensure!(self.tab().draft(cx)? == draft, "参数有变化，请重新收藏");
        let mut library = self.library.clone();
        let folder = library.add(draft.clone());
        self.save(library)?;
        let alias = self
            .library
            .favorites
            .iter()
            .find(|f| f.draft == draft)
            .map(|f| f.label.name.clone())
            .unwrap_or_default();
        self.tab_mut().favorite_alias = alias;
        self.tab_mut().original = draft;
        self.collapsed.remove(&folder);
        self.editing = None;
        self.section = Some(Section::Favorites);
        self.status = "已保存到本机收藏".into();
        Ok(())
    }
    pub(super) fn remove_item(&mut self, item: Item) -> Result<()> {
        let mut library = self.library.clone();
        library.remove(item);
        self.save(library)?;
        self.status = "已移除".into();
        Ok(())
    }

    pub(super) fn toggle_folder(&mut self, name: String) {
        if !self.collapsed.remove(&name) {
            self.collapsed.insert(name);
        }
    }
    pub(super) fn start_edit(&mut self, edit: Edit, w: &mut Window, cx: &mut App) {
        self.editing = Some(edit);
        let name = match edit {
            Edit::NewFolder => String::new(),
            Edit::Rename(Item::Folder(i)) => self.library.folders[i].clone(),
            Edit::Rename(Item::Favorite(i)) => self.library.favorites[i].label.name.clone(),
            _ => unreachable!(),
        };
        write(&self.rename, name, w, cx);
        self.focus_input(&self.rename, w, cx);
    }
    pub(super) fn apply_edit(&mut self, cx: &App) -> Result<()> {
        let Some(op) = self.editing else {
            return Ok(());
        };
        let mut library = self.library.clone();
        let name = read(&self.rename, cx);
        library.edit(op, &name)?;
        self.save(library)?;
        if let Edit::Rename(Item::Favorite(i)) = op {
            let favorite = &self.library.favorites[i];
            for tab in &mut self.tabs {
                if tab.original == favorite.draft {
                    tab.favorite_alias.clone_from(&favorite.label.name);
                }
            }
        }
        self.collapsed.remove(&name);
        self.editing = None;
        self.status = "已保存名称".into();
        Ok(())
    }
    pub(super) fn move_item(&mut self, from: Item, to: Item) -> Result<()> {
        self.editing = None;
        if from != to {
            let mut library = self.library.clone();
            let folder = match to {
                Item::Folder(i) => library.folders[i].clone(),
                Item::Favorite(i) => library.favorites[i].label.folder.clone(),
                _ => String::new(),
            };
            library.move_item(from, to)?;
            self.save(library)?;
            self.collapsed.remove(&folder);
            self.status = "已保存收藏顺序".into();
        }
        Ok(())
    }
}
