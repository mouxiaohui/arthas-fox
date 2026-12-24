use super::*;
#[test]
fn ide_draft_is_data_only() {
    let d = import(Path::new("examples/demo.json")).unwrap();
    assert_eq!(d.method, "track");
    assert_eq!(d.depth, 3);
    let mut data = serde_json::to_value(d).unwrap();
    data["execute"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Draft>(data).is_err());
}
#[test]
fn history_does_not_store_arguments() {
    let mut lib = Library::default();
    let mut d = Draft::example();
    d.args = serde_json::json!({"logisticsNo":"private"});
    lib.remember(d.clone());
    lib.remember(d);
    assert_eq!(lib.history.len(), 1);
    assert!(
        !String::from_utf8(lib.encode().unwrap())
            .unwrap()
            .contains("private")
    );
}

#[test]
fn old_library_and_organization_round_trip() -> Result<()> {
    let mut d = Draft::example();
    let old = serde_json::json!({"favorites":[d],"history":[]});
    let mut lib = Library::decode(serde_json::to_vec(&old)?)?;
    lib.edit(Edit::NewFolder, "同售")?;
    lib.edit(Edit::NewFolder, "调试")?;
    assert!(lib.edit(Edit::NewFolder, "同售").is_err());
    lib.edit(Edit::Rename(Item::Favorite(0)), "拍拍")?;
    lib.move_item(Item::Favorite(0), Item::Folder(0))?;
    lib.move_item(Item::Folder(0), Item::Folder(1))?;
    lib.edit(Edit::Rename(Item::Folder(1)), "物流")?;
    assert_eq!(lib.add(d.clone()), "物流");
    d.method = "options".into();
    d.types.clear();
    d.args = serde_json::json!([]);
    lib.add(d.clone());
    lib.move_item(Item::Favorite(0), Item::Favorite(1))?;
    let mut restored = Library::decode(lib.encode()?)?;
    assert_eq!(restored.folders, ["调试", "物流"]);
    assert_eq!(restored.favorites[0].label.name, "拍拍");
    assert_eq!(restored.favorites[1].draft, d);
    assert_eq!(restored.search("物流 options()"), [Item::Favorite(1)]);
    restored.remove(Item::Folder(1));
    assert!(restored.favorites.iter().all(|f| f.label.folder.is_empty()));
    assert_eq!(restored.favorites.len(), 2);
    Ok(())
}
fn test_path() -> Result<PathBuf> {
    Ok(env::temp_dir().join(format!(
        "arthas-fox-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    )))
}

fn remove_test_files(file: &Path) -> Result<()> {
    fs::remove_file(file)?;
    let lock = file.with_extension("lock");
    fs::remove_file(lock)?;
    Ok(())
}

#[test]
fn another_writer_cannot_replace_the_library_while_locked() -> Result<()> {
    let file = test_path()?;
    let mut library = Library::default();
    library.save_to(&file)?;
    let original = fs::read(&file)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(file.with_extension("lock"))?;
    lock.try_lock()?;
    library.add(Draft::example());
    let rejected = library.save_to(&file);
    let unchanged = fs::read(&file)? == original;
    drop(lock);
    library.save_to(&file)?;
    let saved = Library::decode(fs::read(&file)?)?;
    remove_test_files(&file)?;
    assert!(rejected.unwrap_err().to_string().contains("正在保存"));
    assert!(unchanged);
    assert_eq!(saved.favorites.len(), 1);
    Ok(())
}

#[test]
fn simultaneous_first_writes_have_one_winner() -> Result<()> {
    let file = test_path()?;
    let start = std::sync::Barrier::new(2);
    let save = |name| -> Result<()> {
        let mut library = Library::default();
        library.edit(Edit::NewFolder, name)?;
        start.wait();
        library.save_to(&file)
    };
    let (left, right) = std::thread::scope(|scope| {
        let left = scope.spawn(|| save("left"));
        let right = save("right");
        (left.join().unwrap(), right)
    });
    let stored = Library::decode(fs::read(&file)?)?;
    remove_test_files(&file)?;
    assert_ne!(left.is_ok(), right.is_ok(), "{left:?} {right:?}");
    assert_eq!(
        stored.folders,
        [if left.is_ok() { "left" } else { "right" }]
    );
    Ok(())
}
#[test]
fn stale_window_does_not_overwrite_a_newer_library() -> Result<()> {
    let file = test_path()?;
    let mut first = Library::default();
    first.add(Draft::example());
    first.save_to(&file)?;
    let mut stale = Library::decode(fs::read(&file)?)?;
    first.edit(Edit::NewFolder, "新目录")?;
    first.save_to(&file)?;
    stale.remove(Item::Favorite(0));
    let rejected = stale.save_to(&file);
    let stored = Library::decode(fs::read(&file)?)?;
    remove_test_files(&file)?;
    assert!(rejected.is_err());
    assert_eq!(stored.folders, ["新目录"]);
    assert_eq!(stored.favorites.len(), 1);
    Ok(())
}
#[test]
fn search_distinguishes_overloads_and_skips_values() {
    let mut d = Draft::example();
    d.method = "options".into();
    d.types.clear();
    d.args = serde_json::json!([]);
    let mut lib = Library::default();
    lib.remember(d.clone());
    d.types = vec!["java.lang.String".into()];
    d.args = serde_json::json!("private-arg");
    lib.add(d);
    lib.edit(Edit::Rename(Item::Favorite(0)), "平台").unwrap();
    assert_eq!(
        lib.search("平台 OPTIONS(java.lang.String)"),
        [Item::Favorite(0)]
    );
    assert_eq!(lib.search("options()"), [Item::History(0)]);
    assert_eq!(lib.search("options(String)"), [Item::Favorite(0)]);
    assert_eq!(lib.search("options").len(), 2);
    assert!(lib.search("private-arg").is_empty());
}
