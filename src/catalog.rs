use crate::{Row, Target, simplify};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};
pub fn actions_in(en: bool) -> Vec<Row> {
    let mut rows = actions();
    if en {
        for (row, title) in rows.iter_mut().zip([
            "Windows Settings",
            "Bluetooth",
            "Wi-Fi",
            "Sound",
            "Display",
            "Installed apps",
            "Windows Update",
            "Screen capture",
            "Clipboard history",
            "Personalization",
            "Storage",
            "Recycle Bin",
            "Empty Recycle Bin",
            "Lock computer",
            "Sleep",
            "Restart",
            "Shut down",
            "Sign out",
            "Task Manager",
            "Terminal",
            "Control Panel",
            "Rescan files",
            "Jarvis settings",
            "Quit Jarvis",
        ]) {
            row.title = title.into();
            row.detail = row.detail.replace("Thao tác", "Action");
        }
    }
    rows
}
pub fn localize(rows: &mut [Row]) {
    for row in rows {
        row.detail = match row.detail.as_str() {
            "Gần đây" => "Recent".into(),
            "Ứng dụng" => "Application".into(),
            "Enter để sao chép kết quả" => "Enter to copy the result".into(),
            "Mở đường dẫn" => "Open location".into(),
            "Mở trong trình duyệt" => "Open in browser".into(),
            "Tìm trên web bằng trình duyệt" => "Search the web".into(),
            _ if row.symbol == 5 => row.detail.replace("Dấu trang", "Bookmark"),
            _ => continue,
        };
    }
}
pub fn resolve_recent(link: &Row) -> Option<Row> {
    use windows::{
        Win32::{
            System::Com::CoTaskMemFree,
            UI::Shell::{
                BHID_LinkTargetItem, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
            },
        },
        core::HSTRING,
    };
    let path = link.file_path()?.replace('/', "\\");
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let target: IShellItem = item.BindToHandler(None, &BHID_LinkTargetItem).ok()?;
        let value = target.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let result = value.to_string();
        CoTaskMemFree(Some(value.0.cast()));
        let path = result.ok()?;
        if path.starts_with("\\\\") {
            return None;
        }
        let file = Path::new(&path);
        let metadata = file.metadata().ok()?;
        Some(Row::link(
            &file.file_name()?.to_string_lossy(),
            "Gần đây",
            if metadata.is_dir() { 2 } else { 1 },
            &path,
        ))
    }
}
pub fn actions() -> Vec<Row> {
    let mut list: Vec<_> = [
        ("Cài đặt Windows", "ms-settings:"),
        ("Bluetooth", "ms-settings:bluetooth"),
        ("Wi-Fi", "ms-settings:network-wifi"),
        ("Âm thanh", "ms-settings:sound"),
        ("Màn hình", "ms-settings:display"),
        ("Ứng dụng đã cài", "ms-settings:appsfeatures"),
        ("Windows Update", "ms-settings:windowsupdate"),
        ("Chụp màn hình", "ms-screenclip:"),
        ("Lịch sử clipboard", "ms-settings:clipboard"),
        ("Giao diện Windows", "ms-settings:colors"),
        ("Quản lý dung lượng", "ms-settings:storagesense"),
    ]
    .into_iter()
    .map(|(title, url)| Row::link(title, "Windows", 3, url))
    .collect();
    for (name, cmd) in [
        ("Thùng rác", "recycle"),
        ("Dọn thùng rác", "empty"),
        ("Khóa máy", "lock"),
        ("Ngủ", "sleep"),
        ("Khởi động lại", "restart"),
        ("Tắt máy", "off"),
        ("Đăng xuất", "logout"),
        ("Task Manager", "taskmgr"),
        ("Terminal", "terminal"),
        ("Control Panel", "control"),
        ("Quét lại tệp", "scan"),
        ("Cài đặt Jarvis", "settings"),
        ("Thoát Jarvis", "quit"),
    ] {
        list.push(Row {
            title: name.into(),
            detail: format!("Thao tác  ·  {cmd}"),
            symbol: 3,
            target: Target::Command(cmd),
        });
    }
    list
}
fn links(dir: &Path, recent: bool, rows: &mut Vec<Row>) {
    let Ok(files) = fs::read_dir(dir) else { return };
    for item in files.flatten() {
        let path = item.path();
        if item.file_type().is_ok_and(|ty| ty.is_dir()) && !recent {
            links(&path, recent, rows)
        } else if path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
        {
            let title = path.file_stem().unwrap_or_default().to_string_lossy();
            rows.push(Row::link(
                &title,
                if recent {
                    "Gần đây"
                } else {
                    "Ứng dụng"
                },
                if recent { 1 } else { 0 },
                &path.to_string_lossy(),
            ))
        }
    }
}
fn parse_bookmarks(node: &Value, browser: &str, out: &mut Vec<Row>) {
    if let (Some(url), Some(title)) = (node["url"].as_str(), node["name"].as_str())
        && (url.starts_with("https://") || url.starts_with("http://"))
    {
        out.push(Row::link(
            title,
            &format!("{browser}  ·  Dấu trang"),
            5,
            url,
        ))
    }
    if let Some(children) = node["children"].as_array() {
        for c in children {
            parse_bookmarks(c, browser, out)
        }
    }
}
#[derive(Default)]
pub struct Catalog {
    pub apps: Vec<Row>,
    pub recent: Vec<Row>,
    pub bookmarks: Vec<Row>,
}
impl Catalog {
    pub fn read(bookmarks: bool) -> Self {
        let mut shelf = Self::default();
        for k in ["APPDATA", "ProgramData"] {
            if let Some(base) = env::var_os(k) {
                let root = PathBuf::from(base).join("Microsoft/Windows");
                links(&root.join("Start Menu/Programs"), false, &mut shelf.apps);
                if k == "APPDATA" {
                    links(&root.join("Recent"), true, &mut shelf.recent);
                }
            }
        }
        let _ = store_apps(&mut shelf.apps);
        shelf.apps.sort_by_cached_key(|r| simplify(&r.title));
        shelf.apps.dedup_by(|a, b| a.title == b.title);
        shelf.recent.sort_by_cached_key(|r| {
            std::cmp::Reverse(if let Target::Open(path) = &r.target {
                fs::metadata(path).and_then(|m| m.modified()).ok()
            } else {
                None
            })
        });
        if bookmarks && let Some(base) = env::var_os("LOCALAPPDATA") {
            for (browser, path) in [
                ("Chrome", "Google/Chrome"),
                ("Edge", "Microsoft/Edge"),
                ("Brave", "BraveSoftware/Brave-Browser"),
                ("Cốc Cốc", "CocCoc/Browser"),
                ("Vivaldi", "Vivaldi"),
            ] {
                let Ok(entries) = fs::read_dir(PathBuf::from(&base).join(path).join("User Data"))
                else {
                    continue;
                };
                for entry in entries.flatten() {
                    let file = entry.path().join("Bookmarks");
                    if !file.metadata().is_ok_and(|m| m.len() < 32_000_000) {
                        continue;
                    }
                    if let Ok(bytes) = fs::read(file)
                        && let Ok(v) = serde_json::from_slice::<Value>(&bytes)
                        && let Some(roots) = v["roots"].as_object()
                    {
                        for node in roots.values() {
                            parse_bookmarks(node, browser, &mut shelf.bookmarks)
                        }
                    }
                }
            }
        }
        shelf
    }
}
fn store_apps(out: &mut Vec<Row>) -> windows::core::Result<()> {
    use windows::Win32::{
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Variant::VARIANT,
        },
        UI::Shell::{IShellDispatch, Shell},
    };
    unsafe {
        let shell: IShellDispatch = CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER)?;
        let entries = shell
            .NameSpace(&VARIANT::from("shell:AppsFolder"))?
            .Items()?;
        for i in 0..entries.Count()? {
            if let Ok(entry) = entries.Item(&VARIANT::from(i))
                && let (Ok(title), Ok(id)) = (entry.Name(), entry.Path())
            {
                let id = id.to_string();
                if id.contains('!') && !id.contains(['/', '\\', ':']) {
                    out.push(Row::link(
                        &title.to_string(),
                        "Windows Apps",
                        0,
                        &format!("shell:AppsFolder\\{id}"),
                    ));
                }
            }
        }
    }
    Ok(())
}
pub fn filter(rows: &[Row], query: &str) -> Vec<Row> {
    let q = simplify(query);
    let mut hits = vec![];
    for r in rows {
        if q.is_empty() {
            hits.push((0, r.clone()));
            continue;
        }
        let key = simplify(&r.title);
        let initials: String = key
            .split(|c: char| !c.is_alphanumeric())
            .filter_map(|w| w.chars().next())
            .collect();
        let rank = if key == q {
            0
        } else if initials == q {
            1
        } else if key.starts_with(&q) {
            2
        } else if q.split_whitespace().all(|t| key.contains(t))
            || (r.symbol == 3 && r.detail.contains(&q))
            || (r.symbol == 5
                && matches!(&r.target, Target::Open(url) if url.to_lowercase().contains(&q)))
        {
            3
        } else {
            continue;
        };
        hits.push((rank, r.clone()));
    }
    hits.sort_by_key(|r| r.0);
    hits.into_iter().map(|(_, r)| r).take(80).collect()
}
pub fn clipboard() -> Vec<Row> {
    use windows::ApplicationModel::DataTransfer::Clipboard;
    let mut rows = vec![];
    if let Ok(items) = Clipboard::GetHistoryItemsAsync()
        .and_then(|op| op.join())
        .and_then(|list| list.Items())
    {
        for item in items {
            if let Ok(text) = item
                .Content()
                .and_then(|v| v.GetTextAsync())
                .and_then(|a| a.join())
            {
                let value = text.to_string_lossy();
                if !value.trim().is_empty() {
                    rows.push(Row {
                        title: value
                            .lines()
                            .next()
                            .unwrap_or("")
                            .chars()
                            .take(120)
                            .collect(),
                        detail: "Enter để sao chép".into(),
                        symbol: 4,
                        target: Target::Copy(value),
                    })
                }
            }
        }
    }
    if rows.is_empty() {
        rows.push(Row::link(
            "Bật lịch sử clipboard",
            "Cài đặt Windows · Win + V",
            4,
            "ms-settings:clipboard",
        ))
    }
    rows
}
#[test]
fn shortcuts() {
    let rows = vec![Row::link("Visual Studio Code", "", 0, "")];
    assert_eq!(filter(&rows, "vsc").len(), 1);
    let mut found = vec![];
    parse_bookmarks(
        &serde_json::json!({"children":[{"name":"sample","url":"https://example.org"},{"name":"skip","url":"file:///a"}]}),
        "Browser",
        &mut found,
    );
    assert_eq!(found.len(), 1);
}
