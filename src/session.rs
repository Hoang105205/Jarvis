use jarvis::ranking::{self, Boost};
use jarvis::{
    Row, Target,
    catalog::{self, Catalog},
    disk::{self, Query, Shared},
    folder, intent, simplify,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
pub const RESULTS: u32 = WM_APP + 41;
pub const PROGRESS: u32 = WM_APP + 42;
pub const MODES: [&str; 5] = ["Tất cả", "Ứng dụng", "Tệp", "Thao tác", "Clipboard"];
pub const MODES_EN: [&str; 5] = ["All", "Apps", "Files", "Actions", "Clipboard"];
pub fn home() -> Vec<Row> {
    MODES[1..]
        .iter()
        .enumerate()
        .map(|(n, name)| Row {
            title: name.to_string(),
            detail: format!("Ctrl + {}", n + 1),
            symbol: [0, 2, 3, 4][n],
            target: Target::Mode(n + 1),
        })
        .collect()
}
#[derive(Default, Clone)]
pub struct Prefs {
    pub tone: u8,
    pub solid: bool,
    pub bookmarks: bool,
    pub key: u8,
    pub exclude: String,
    pub extra: Value,
    pub usage: Value,
}
impl Prefs {
    pub fn read() -> Self {
        let config = fs::read(folder().join("settings.json")).unwrap_or_default();
        let v = serde_json::from_slice::<serde_json::Value>(&config).unwrap_or_default();
        Self::parse(v)
    }
    fn parse(v: Value) -> Self {
        let mut extra = v["v3"].clone();
        if !extra.is_object() {
            extra = json!({})
        }
        if !extra["en"].is_boolean() {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            extra["en"] = json!(unsafe { GetUserDefaultUILanguage() } & 1023 != 42);
        }
        let mut usage = v["usage"].clone();
        if !usage.is_array() {
            usage = json!([]);
            let legacy: HashMap<String, String> =
                serde_json::from_value(v["chosen"].clone()).unwrap_or_default();
            for (q, path) in legacy {
                let title = std::path::Path::new(&path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                let symbol =
                    if path.starts_with("shell:") || path.to_ascii_lowercase().ends_with(".lnk") {
                        0
                    } else {
                        1
                    };
                ranking::record(
                    &mut usage,
                    &q,
                    &Row::link(&title, "", symbol, &path),
                    4,
                    ranking::now(),
                );
            }
        }
        Self {
            tone: v["theme"].as_u64().unwrap_or(0).min(2) as u8,
            solid: v["solid"].as_bool().unwrap_or(false),
            bookmarks: v["bookmarks"].as_bool().unwrap_or(false),
            key: v["key"].as_u64().unwrap_or_default().min(2) as u8,
            exclude: v["excluded"].as_str().unwrap_or("").to_owned(),
            extra,
            usage,
        }
    }
    fn enabled(&self) -> bool {
        self.extra["learning"] != false
    }
    fn english(&self) -> bool {
        self.extra["en"] == true
    }
    pub fn home(&self) -> Vec<Row> {
        if self.extra["suggestions"] != false {
            let rows = Boost::suggestions(&self.usage, self.english(), ranking::now());
            if !rows.is_empty() {
                return rows;
            }
        }
        let mut rows = home();
        if self.english() {
            for (i, r) in rows.iter_mut().enumerate() {
                r.title = MODES_EN[i + 1].into()
            }
        }
        rows
    }
    pub fn record(&mut self, query: &str, row: &Row, weight: u32) {
        if self.enabled() {
            ranking::record(&mut self.usage, query, row, weight, ranking::now());
        }
    }
    pub fn forget(&mut self) {
        self.usage = json!([])
    }
    pub fn save(&self) -> bool {
        self.save_in(&folder())
    }
    fn save_in(&self, base: &std::path::Path) -> bool {
        let data = serde_json::json!({"theme":self.tone,"solid":self.solid,"bookmarks":self.bookmarks,"key":self.key,"usage":self.usage,"v3":self.extra,"excluded":self.exclude});
        fs::create_dir_all(base)
            .and_then(|_| fs::write(base.join("settings.tmp"), data.to_string()))
            .and_then(|_| fs::rename(base.join("settings.tmp"), base.join("settings.json")))
            .is_ok()
    }
}
struct Work {
    ticket: usize,
    mode: usize,
    text: String,
    usage: Value,
    en: bool,
    marks: bool,
    reload: bool,
}
pub struct Search {
    pub lib: Shared,
    seq: Arc<AtomicUsize>,
    requests: Sender<Work>,
    pub answers: Receiver<(usize, Vec<Row>)>,
    pub refresh: Box<dyn Fn()>,
}
fn post(id: usize, code: u32) {
    unsafe {
        PostMessageW(id as _, code, 0, 0);
    }
}
impl Search {
    pub fn launch(id: usize, prefs: &Prefs) -> Self {
        let lib = Shared::default();
        let roots = disk::drives()
            .into_iter()
            .filter(|r| {
                !prefs
                    .exclude
                    .contains(r.to_string_lossy().chars().next().unwrap())
            })
            .collect();
        let refresh = Box::new(disk::start(lib.clone(), roots, move || post(id, PROGRESS)));
        let (requests, inbox) = channel::<Work>();
        let (send, answers) = channel();
        let seq = Arc::new(AtomicUsize::new(0));
        let reader = lib.clone();
        let now = seq.clone();
        thread::spawn(move || {
            unsafe {
                windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0);
            }
            let mut loaded = None;
            let mut apps = Catalog::default();
            while let Ok(mut task) = inbox.recv() {
                for w in inbox.try_iter() {
                    task = w
                }
                if task.reload || loaded != Some(task.marks) {
                    apps = Catalog::read(task.marks);
                    loaded = Some(task.marks);
                }
                let current = || task.ticket == now.load(Ordering::Relaxed);
                if !current() {
                    continue;
                }
                let mut rows = resolve(&task, &apps, &reader, &current);
                if task.en {
                    catalog::localize(&mut rows)
                }
                if current() && send.send((task.ticket, rows)).is_ok() {
                    post(id, RESULTS)
                }
            }
        });
        Self {
            lib,
            seq,
            requests,
            answers,
            refresh,
        }
    }
    pub fn run(&self, mode: usize, text: String, p: &Prefs, reload: bool) -> usize {
        let ticket = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        if mode != 0 || !text.trim().is_empty() || reload {
            let _ = self.requests.send(Work {
                ticket,
                mode,
                text,
                en: p.english(),
                usage: if p.enabled() {
                    p.usage.clone()
                } else {
                    Value::Null
                },
                marks: p.bookmarks,
                reload,
            });
        }
        ticket
    }
}
fn resolve(w: &Work, c: &Catalog, index: &Shared, current: &dyn Fn() -> bool) -> Vec<Row> {
    let t = w.text.trim();
    if w.mode == 4 {
        return vec![];
    }
    if w.mode == 3 {
        return catalog::filter(&catalog::actions_in(w.en), t);
    }
    let boost = Boost::new(&w.usage, t, ranking::now());
    if w.mode == 1 {
        let mut rows = catalog::filter(&c.apps, t);
        boost.merge(&mut rows, t);
        return rows;
    }
    if t.is_empty() {
        return if w.mode == 2 {
            c.recent
                .iter()
                .take(80)
                .take_while(|_| current())
                .filter_map(catalog::resolve_recent)
                .collect()
        } else {
            home()
        };
    }
    if let Some((prefix, needle)) = t.split_once(':')
        && matches!(prefix, "in" | "nd" | "text" | "content")
    {
        let term = simplify(needle.trim());
        if term.is_empty() {
            return vec![];
        }
        thread::sleep(Duration::from_millis(240));
        if !current() {
            return vec![];
        }
        let mut rows = vec![];
        let mut docs = index.read().unwrap().documents();
        let user = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from);
        docs.sort_unstable_by_key(|p| !user.as_ref().is_some_and(|u| p.starts_with(u)));
        let start = Instant::now();
        for path in docs {
            if !current() || rows.len() == 20 || start.elapsed() > Duration::from_secs(8) {
                break;
            }
            if disk::has_text(&path, &term) {
                rows.push(Row::link(
                    &path.file_name().unwrap_or_default().to_string_lossy(),
                    &path.to_string_lossy(),
                    1,
                    &path.to_string_lossy(),
                ))
            }
        }
        return rows;
    }
    let mut out = vec![];
    if w.mode == 0 {
        if let Some(answer) = intent::quick(t) {
            return vec![answer];
        }
        out.extend(catalog::filter(&c.apps, t).into_iter().take(12));
        out.extend(catalog::filter(&catalog::actions_in(w.en), t));
        out.extend(catalog::filter(&c.bookmarks, t).into_iter().take(6));
    }
    out.extend(index.read().unwrap().ranked(&Query::new(t), Some(&boost)));
    if w.mode == 0 {
        boost.merge(&mut out, t)
    }
    if w.mode == 0 {
        out.push(intent::web(t))
    }
    out
}

#[test]
fn migration_and_learning_controls() {
    let mut p = Prefs::parse(json!({"chosen":{"test":r"D:\test.pdf"},"v3":{"en":true}}));
    assert_eq!(p.home()[0].title, "test.pdf");
    p.extra["suggestions"] = json!(false);
    assert_eq!(p.home()[0].title, "Apps");
    p.forget();
    p.extra["learning"] = json!(false);
    p.record("demo", &Row::link("demo", "", 1, r"D:\demo"), 4);
    assert_eq!(p.usage, json!([]));
}
#[test]
fn upgrade_portable_restart_and_restore() {
    let base = std::env::temp_dir().join(format!("jarvis-v3-upgrade-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let path = base.join("settings.json");
    let old = json!({"theme":2,"solid":true,"bookmarks":true,"key":1,"excluded":"EF","chosen":{"report":r"D:\demo\report.pdf"}});
    fs::write(&path, old.to_string()).unwrap();
    let read = || serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap();
    let mut prefs = Prefs::parse(read());
    prefs.extra["learning"] = json!(false);
    for _ in 0..2 {
        assert!(prefs.save_in(&base));
        prefs = Prefs::parse(read());
        assert_eq!(prefs.tone, 2);
        assert!(prefs.solid && prefs.bookmarks);
        assert_eq!(prefs.key, 1);
        assert_eq!(prefs.exclude, "EF");
        assert_eq!(prefs.home()[0].title, "report.pdf");
        assert!(!prefs.enabled());
        assert!(!base.join("settings.tmp").exists());
    }
    fs::write(&path, old.to_string()).unwrap();
    assert_eq!(read(), old);
    fs::remove_file(path).unwrap();
    fs::remove_dir(base).unwrap();
}
