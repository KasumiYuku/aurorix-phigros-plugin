use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use aurorix_phigros_plugin::settings::{Settings, SettingsStore};

const WRITERS: usize = 16;

static DIRECTORY: AtomicU64 = AtomicU64::new(0);

fn scratch_dir() -> PathBuf {
    let seq = DIRECTORY.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("phigros-settings-{}-{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("临时目录应当可建");
    dir
}

fn temporary_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("目录应当可读")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
    names.sort();
    names
}

fn read_config(path: &Path) -> HashMap<String, String> {
    let text = std::fs::read_to_string(path).expect("配置文件应当可读");
    serde_json::from_str::<HashMap<String, String>>(&text).expect("配置文件必须是完整 JSON")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_saves_never_truncate_the_config() {
    let dir = scratch_dir();
    let path = dir.join("config.json");
    let store = Arc::new(SettingsStore::load(Some(path.clone())));
    let mut handles = Vec::with_capacity(WRITERS);
    for index in 0..WRITERS {
        let store = Arc::clone(&store);
        let path = path.clone();
        handles.push(tokio::spawn(async move {
            let value = (6 + index).to_string();
            store
                .apply(&[(String::from("search_limit"), value)])
                .await
                .expect("合法值应当落盘");
            let snapshot = read_config(&path);
            assert!(
                snapshot.contains_key("search_limit"),
                "第 {index} 次写后缺少配置项"
            );
            assert!(
                Settings::parse(&snapshot).is_ok(),
                "第 {index} 次写后配置不可解析"
            );
        }));
    }
    for handle in handles {
        handle.await.expect("写任务");
    }
    assert_eq!(temporary_files(&dir), Vec::<String>::new(), "写盘后不得残留临时文件");

    store
        .apply(&[(String::from("letter_songs"), String::from("7"))])
        .await
        .expect("末尾写应当成功");
    let file = read_config(&path);
    assert_eq!(file, store.values(), "文件终态必须与内存快照一致");
    assert_eq!(file.get("letter_songs").map(String::as_str), Some("7"));
    assert!(Settings::parse(&file).expect("终态合法").letter_songs == 7);
    assert!(Settings::parse(&file).expect("终态合法").search_limit >= 6);
    assert_eq!(temporary_files(&dir), Vec::<String>::new(), "写完不得残留临时文件");

    let entries: Vec<String> = std::fs::read_dir(&dir)
        .expect("目录应当可读")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(entries, vec![String::from("config.json")]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rejected_values_leave_the_previous_file_intact() {
    let dir = scratch_dir();
    let path = dir.join("config.json");
    let store = SettingsStore::load(Some(path.clone()));
    store
        .apply(&[(String::from("search_limit"), String::from("88"))])
        .await
        .expect("合法值应当落盘");
    let before = read_config(&path);
    assert!(store
        .apply(&[(String::from("search_limit"), String::from("3"))])
        .await
        .is_err());
    assert_eq!(store.get().search_limit, 88);
    assert_eq!(read_config(&path), before, "非法值不得动到磁盘上的配置");
    assert_eq!(temporary_files(&dir), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&dir);
}
