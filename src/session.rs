use jarvis::{
    Row, Target,
    catalog::{self, Catalog},
    disk::{self, Query, Shared},
    folder, intent, simplify,
};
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
#[derive(Default)]
pub struct Prefs {
    pub tone: u8,
    pub solid: bool,
    pub bookmarks: bool,
    pub key: u8,
    pub exclude: String,
    pub learned: HashMap<String, String>,
}
impl Prefs {
    pub fn read() -> Self {
        let config = fs::read(folder().join("settings.json")).unwrap_or_default();
        let v = serde_json::from_slice::<serde_json::Value>(&config).unwrap_or_default();
        Self {
            tone: v["theme"].as_u64().unwrap_or(0).min(2) as u8,
            solid: v["solid"].as_bool().unwrap_or(false),
            bookmarks: v["bookmarks"].as_bool().unwrap_or(false),
            key: v["key"].as_u64().unwrap_or_default().min(2) as u8,
            exclude: v["excluded"].as_str().unwrap_or("").to_owned(),
            learned: serde_json::from_value(v["chosen"].clone()).unwrap_or_default(),
        }
    }
    pub fn save(&self) -> bool {
        let data = serde_json::json!({"theme":self.tone,"solid":self.solid,"bookmarks":self.bookmarks,"key":self.key,"chosen":self.learned,"excluded":self.exclude});
        let base = folder();
        fs::create_dir_all(&base)
            .and_then(|_| fs::write(base.join("settings.json"), data.to_string()))
            .is_ok()
    }
}
struct Work {
    ticket: usize,
    mode: usize,
    text: String,
    favorite: Option<String>,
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
                let rows = resolve(&task, &apps, &reader, &current);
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
            let favorite = p.learned.get(&simplify(text.trim())).cloned();
            let _ = self.requests.send(Work {
                ticket,
                mode,
                text,
                favorite,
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
        return catalog::filter(&catalog::clipboard(), t);
    }
    if w.mode == 3 {
        return catalog::filter(&catalog::actions(), t);
    }
    if w.mode == 1 {
        return catalog::filter(&c.apps, t);
    }
    if t.is_empty() {
        return if w.mode == 2 {
            c.recent.clone()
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
        out.extend(catalog::filter(&catalog::actions(), t));
        out.extend(catalog::filter(&c.bookmarks, t).into_iter().take(6));
    }
    out.extend(index.read().unwrap().search(&Query::new(t)));
    if let Some(chosen) = &w.favorite
        && let Some(n) = out
            .iter()
            .position(|r| matches!(&r.target,Target::Open(v) if v==chosen))
    {
        out[..=n].rotate_right(1)
    }
    if w.mode == 0 {
        out.push(intent::web(t))
    }
    out
}
