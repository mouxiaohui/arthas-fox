//! 本机收藏、调用历史和草稿文件导入。
//!
//! [`Library`] 的编辑操作只改内存，调用 [`Library::save`] 才会写入磁盘。
//! 收藏保留原始实参，历史通过 [`Library::remember`] 替换为空模板。

use crate::invoke::Draft;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// 与单条收藏关联的显示信息，修改别名或目录不会改变调用参数。
#[derive(Default, Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Label {
    /// 收藏别名，留空时由界面显示方法签名。
    pub name: String,
    /// 所属目录名，空串表示未分组。
    pub folder: String,
}

// 为兼容旧版，磁盘上仍按相同下标分别保存草稿和标签。读入后合并，避免排序时错位。
#[derive(Deserialize, Serialize)]
struct Stored {
    favorites: Vec<Draft>,
    history: Vec<Draft>,
    #[serde(default)]
    folders: Vec<String>,
    #[serde(default)]
    labels: Vec<Label>,
}

/// 一条可重新打开的收藏，包含完整草稿和显示信息。
#[derive(Clone)]
pub struct Favorite {
    /// 用户确认保存的草稿，可能含有敏感参数。
    pub draft: Draft,
    /// 用于搜索和归类的本地信息。
    pub label: Label,
}

/// 当前窗口持有的收藏库快照，保留上次读取或成功保存的文件内容用于冲突检测。
#[derive(Default, Clone)]
pub struct Library {
    /// 按用户排列顺序保存的收藏。
    pub favorites: Vec<Favorite>,
    /// 新记录排在前面。通过 [`Self::remember`] 新增时最多保留 30 条。
    pub history: Vec<Draft>,
    /// 按显示顺序排列的一级目录，不含未分组入口。
    pub folders: Vec<String>,
    source: Option<Vec<u8>>,
}

/// 当前快照中的条目位置。增删或移动后索引可能失效，请重新查找。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// 在 [`Library::favorites`] 中的索引。
    Favorite(usize),
    /// 在 [`Library::folders`] 中的索引。
    Folder(usize),
    /// 在 [`Library::history`] 中的索引。
    History(usize),
    /// 未分组入口，可作为收藏拖放的目标。
    Root,
}

/// 目录和收藏名称的编辑操作。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// 在目录列表末尾创建一级目录。
    NewFolder,
    /// 修改目录名称或收藏别名。
    Rename(Item),
}

// 沿用改名前的目录，让新旧客户端共享收藏、历史和同一把文件锁。
fn location() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").context("没有找到 LOCALAPPDATA")?)
            .join("ArthasStudio")
            .join("library.json"),
    )
}
impl Library {
    /// 读取当前用户的 `library.json`，文件不存在时返回空库。
    ///
    /// # Errors
    ///
    /// 无法定位或读取文件、JSON 无法解析或标签数量不匹配时返回错误。
    /// 调用方应保留原文件，避免把读取失败当成首次启动。
    pub fn load() -> Result<Self> {
        let path = location()?;
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Self::decode(fs::read(path)?)
    }
    fn decode(bytes: Vec<u8>) -> Result<Self> {
        let Stored {
            favorites,
            history,
            folders,
            labels,
        } = serde_json::from_slice(&bytes)?;
        ensure!(
            labels.is_empty() || labels.len() == favorites.len(),
            "收藏名称与记录数量不符"
        );
        let mut labels = labels.into_iter();
        let favorites = favorites
            .into_iter()
            .map(|draft| Favorite {
                draft,
                label: labels.next().unwrap_or_default(),
            })
            .collect();
        Ok(Self {
            favorites,
            history,
            folders,
            source: Some(bytes),
        })
    }
    fn encode(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec_pretty(&Stored {
            folders: self.folders.clone(),
            favorites: self.favorites.iter().map(|f| f.draft.clone()).collect(),
            labels: self.favorites.iter().map(|f| f.label.clone()).collect(),
            history: self.history.clone(),
        })?)
    }

    /// 把当前快照写入本机收藏库。收藏中的实际参数会以明文落盘。
    ///
    /// # Errors
    ///
    /// 另一个写入者持锁时立即返回错误，可等其完成后再试。
    /// 若文件内容与快照不一致，应重新加载并核对改动，避免覆盖其他窗口的更新。
    /// 文件读写或替换失败时同样返回错误，当前快照的比较基准保持不变。
    pub fn save(&mut self) -> Result<()> {
        self.save_to(&location()?)
    }
    fn save_to(&mut self, file: &Path) -> Result<()> {
        fs::create_dir_all(file.parent().context("收藏库路径缺少父目录")?)?;
        // 替换 JSON 会改变文件身份，所以各进程锁定同一个独立文件，并持锁到替换完成。
        // 关闭句柄即可释放锁。删除锁文件可能让后来的写入者锁住另一个文件。
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(file.with_extension("lock"))
            .context("无法打开收藏库锁文件")?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                anyhow::bail!("另一个窗口正在保存收藏库，请稍后再试")
            }
            Err(std::fs::TryLockError::Error(error)) => {
                return Err(error).context("锁定收藏库失败");
            }
        }
        let current = if file.try_exists()? {
            Some(fs::read(file)?)
        } else {
            None
        };
        ensure!(
            current == self.source,
            "收藏库已在其他窗口更新，请重新打开客户端后再保存"
        );
        let bytes = self.encode()?;
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, &bytes)?;
        fs::rename(tmp, file)?;
        self.source = Some(bytes);
        Ok(())
    }

    /// 将新草稿插入未分组收藏的首位并返回空串。相同草稿已存在时只返回原目录名。
    pub fn add(&mut self, draft: Draft) -> String {
        if let Some(f) = self.favorites.iter().find(|f| f.draft == draft) {
            return f.label.folder.clone();
        }
        self.favorites.insert(
            0,
            Favorite {
                draft,
                label: Label::default(),
            },
        );
        String::new()
    }

    /// 新建或重命名目录，也可修改收藏别名。空别名表示恢复默认显示。
    ///
    /// # Errors
    ///
    /// 目录名为空、重复、使用保留名称，或条目类型不支持改名时返回错误。
    ///
    /// # Panics
    ///
    /// 传入越界的收藏或目录索引时可能 panic。
    pub fn edit(&mut self, op: Edit, value: &str) -> Result<()> {
        let name = value.trim();
        if let Edit::Rename(Item::Favorite(i)) = op {
            self.favorites[i].label.name = name.into();
            return Ok(());
        }
        ensure!(!name.is_empty() && name != "未分组", "请填写有效的目录名");
        ensure!(
            !self
                .folders
                .iter()
                .enumerate()
                .any(|(i, x)| x == name && op != Edit::Rename(Item::Folder(i))),
            "目录名已存在"
        );
        match op {
            Edit::NewFolder => self.folders.push(name.into()),
            Edit::Rename(Item::Folder(i)) => {
                let old = std::mem::replace(&mut self.folders[i], name.into());
                self.reassign(&old, name);
            }
            _ => anyhow::bail!("请选择收藏或目录"),
        }
        Ok(())
    }
    fn reassign(&mut self, old: &str, new: &str) {
        for f in &mut self.favorites {
            if f.label.folder == old {
                f.label.folder = new.into();
            }
        }
    }

    /// 移除条目。删除目录时将其中的收藏移回未分组，删除未分组入口无效。
    ///
    /// # Panics
    ///
    /// 条目索引越界时会 panic。
    pub fn remove(&mut self, item: Item) {
        match item {
            Item::History(i) => {
                self.history.remove(i);
            }
            Item::Favorite(i) => {
                self.favorites.remove(i);
            }
            Item::Folder(i) => {
                let old = self.folders.remove(i);
                self.reassign(&old, "");
            }
            Item::Root => {}
        }
    }

    /// 按拖放目标调整顺序。拖到目录或未分组入口时，收藏排在该组首位。
    ///
    /// # Errors
    ///
    /// 目录只能移到其他目录的位置，收藏不能移到历史记录上。
    ///
    /// # Panics
    ///
    /// 源条目或目标条目的索引越界时可能 panic。
    pub fn move_item(&mut self, from: Item, to: Item) -> Result<()> {
        if from == to {
            return Ok(());
        }
        match (from, to) {
            (Item::Folder(i), Item::Folder(j)) => {
                let name = self.folders.remove(i);
                self.folders.insert(j, name);
            }
            (Item::Favorite(i), target) => {
                let (index, folder) = match target {
                    Item::Folder(j) => (0, self.folders[j].clone()),
                    Item::Favorite(j) => (j, self.favorites[j].label.folder.clone()),
                    Item::Root => (0, String::new()),
                    _ => anyhow::bail!("请拖到收藏或目录上"),
                };
                let mut f = self.favorites.remove(i);
                f.label.folder = folder;
                self.favorites.insert(index, f);
            }
            _ => anyhow::bail!("请将目录拖到另一个目录上"),
        }
        Ok(())
    }

    /// 在目录、别名、类名、签名和 Bean 名中匹配全部关键词，先返回收藏再返回历史。
    ///
    /// 按空白拆词，忽略大小写。实际参数不参与搜索。
    pub fn search(&self, query: &str) -> Vec<Item> {
        let query = query.to_lowercase();
        let matches = |d: &Draft, folder: &str, name: &str| {
            let haystack = format!(
                "{} {} {}.{} {}.{} {}",
                folder,
                name,
                d.class,
                d.signature(),
                d.class,
                d.short_signature(),
                d.bean
            )
            .to_lowercase();
            query.split_whitespace().all(|term| haystack.contains(term))
        };
        let favorites = self
            .favorites
            .iter()
            .enumerate()
            .filter(|(_, f)| matches(&f.draft, &f.label.folder, &f.label.name))
            .map(|(i, _)| Item::Favorite(i));
        let history = self
            .history
            .iter()
            .enumerate()
            .filter(|(_, d)| matches(d, "", ""))
            .map(|(i, _)| Item::History(i));
        favorites.chain(history).collect()
    }

    /// 把实参替换为空模板后加入历史。相同模板移到首位，仅保留最近 30 条。
    pub fn remember(&mut self, mut d: Draft) {
        d.args = d.shape();
        self.history.retain(|item| item != &d);
        self.history.insert(0, d);
        self.history.truncate(30);
    }
}

/// 从本地 JSON 文件读取一份草稿，不挂载 JVM，也不执行方法。
///
/// # Errors
///
/// 文件无法读取、超过 512 KiB、包含未知字段、结构不符或版本不是 `1` 时返回错误。
/// 参数与方法的匹配关系留到生成命令和执行前检查。
pub fn import(path: &Path) -> Result<Draft> {
    ensure!(path.metadata()?.len() <= 512 * 1024, "草稿超过 512 KiB");
    let draft: Draft = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(draft.version == 1, "仅支持 version 1 的调用草稿");
    Ok(draft)
}

#[cfg(test)]
mod tests;
