//! Clipboard work is serialized off the UI thread. No listener until explicit consent.
mod native;
mod vault;
use jarvis::{Row, Target, simplify};
pub use native::Focus;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::DataExchange::*,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};
pub const UPDATE: u32 = WM_APP + 119;
const MB: usize = 1024 * 1024;
const MAX_IMAGE: usize = 24 * MB;

#[derive(Clone)]
pub struct Config {
    pub mode: u8,
    pub paused: bool,
    pub ignore: String,
    pub limit: usize,
    pub days: u64,
    pub mib: usize,
    pub english: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: 0,
            paused: false,
            ignore: String::new(),
            limit: 500,
            days: 30,
            mib: 200,
            english: false,
        }
    }
}
impl Config {
    fn text(&self, en: &str, vi: &str) -> String {
        if self.english { en.into() } else { vi.into() }
    }
    fn allows(&self, epoch: &AtomicU64, version: u64) -> bool {
        matches!(self.mode, 1 | 2) && !self.paused && epoch.load(Ordering::SeqCst) == version
    }
    fn limits(&self) -> (usize, usize) {
        if self.mode == 1 {
            (200, 64 * MB)
        } else {
            (self.limit.clamp(1, 5000), self.mib.clamp(1, 512) * MB)
        }
    }
    fn blocked(&self, source: &str) -> bool {
        self.ignore
            .split([',', ';', '\n'])
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .any(|v| {
                source.is_empty()
                    || v.eq_ignore_ascii_case(source)
                    || source
                        .strip_suffix(".exe")
                        .is_some_and(|s| s.eq_ignore_ascii_case(v))
            })
    }
}
#[derive(Clone)]
pub struct Item {
    pub id: u64,
    pub row: Row,
    pub pinned: bool,
    pub text: String,
    pub files: Vec<String>,
    pub image: Option<Arc<Vec<u8>>>,
}
pub enum Event {
    Rows(usize, Vec<Item>, String),
    Copied(usize, Option<Focus>),
    Notice(String),
}
enum Job {
    Config(Config, bool),
    Capture(u32, u64),
    Search(u64, String, usize, bool),
    Pin(u64),
    Delete(u64),
    Clear(bool),
    Copy(u64, bool, Option<Focus>, u64, u32),
    Close,
    Stop,
}
pub struct Clips {
    pub events: Receiver<Event>,
    tx: Sender<Job>,
    stopped: Receiver<()>,
    hwnd: usize,
    listening: bool,
    skip: bool,
    last: std::cell::Cell<u32>,
    epoch: Arc<AtomicU64>,
    ticket: Arc<AtomicU64>,
}
impl Clips {
    pub fn new(hwnd: HWND, config: Config) -> Self {
        let (tx, rx) = mpsc::channel();
        let (notify, events) = mpsc::channel();
        let id = hwnd as usize;
        let epoch = Arc::new(AtomicU64::new(0));
        let ver = epoch.clone();
        let ticket = Arc::new(AtomicU64::new(0));
        let newest = ticket.clone();
        let (exit, stopped) = mpsc::channel();
        std::thread::spawn(move || {
            worker(
                id,
                rx,
                notify,
                ver,
                newest,
                vault::Store::new(jarvis::folder().join("clips-v1")),
            );
            let _ = exit.send(());
        });
        let mut s = Self {
            events,
            tx,
            stopped,
            hwnd: id,
            listening: false,
            skip: false,
            last: std::cell::Cell::new(0),
            epoch,
            ticket,
        };
        s.configure(config);
        s
    }
    pub fn configure(&mut self, config: Config) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        let listen = matches!(config.mode, 1 | 2) && !config.paused;
        unsafe {
            if self.listening && !listen {
                RemoveClipboardFormatListener(self.hwnd as _);
                self.listening = false;
            }
            if listen {
                self.last.set(GetClipboardSequenceNumber());
            }
            if listen && !self.listening {
                self.listening = AddClipboardFormatListener(self.hwnd as _) != 0;
            }
        }
        self.send(Job::Config(config, listen && !self.listening));
    }
    pub fn changed(&mut self) {
        if !self.listening {
            return;
        }
        let n = unsafe { GetClipboardSequenceNumber() };
        if n == self.last.get() {
            return;
        }
        self.last.set(n);
        if std::mem::take(&mut self.skip) {
            return;
        }
        self.send(Job::Capture(n, self.epoch.load(Ordering::SeqCst)))
    }
    fn send(&self, j: Job) {
        let _ = self.tx.send(j);
    }
    pub fn search(&self, text: &str, filter: usize, opening: bool) -> usize {
        let ticket = self.ticket.fetch_add(1, Ordering::SeqCst) + 1;
        self.send(Job::Search(ticket, text.to_owned(), filter, opening));
        ticket as usize
    }
    pub fn pin(&self, id: u64) {
        self.send(Job::Pin(id))
    }
    pub fn delete(&self, id: u64) {
        self.send(Job::Delete(id))
    }
    pub fn clear(&self, all: bool) {
        // Discard clipboard updates posted to the GUI before the user cleared history.
        if self.listening {
            self.last.set(unsafe { GetClipboardSequenceNumber() });
        }
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.send(Job::Clear(all))
    }
    pub fn skip_next(&mut self) {
        // A pending update from before the click must not consume "ignore next".
        if self.listening {
            self.last.set(unsafe { GetClipboardSequenceNumber() });
        }
        self.skip = true
    }
    pub fn copy(&self, id: u64, plain: bool, paste: Option<Focus>) {
        self.send(Job::Copy(
            id,
            plain,
            paste,
            self.ticket.load(Ordering::SeqCst),
            unsafe { GetClipboardSequenceNumber() },
        ))
    }
    pub fn close(&self) {
        self.ticket.fetch_add(1, Ordering::SeqCst);
        self.send(Job::Close)
    }
}
impl Drop for Clips {
    fn drop(&mut self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        if self.listening {
            unsafe {
                RemoveClipboardFormatListener(self.hwnd as _);
            }
        }
        self.ticket.fetch_add(1, Ordering::SeqCst);
        self.send(Job::Stop);
        // A delayed clipboard provider must not block shutdown indefinitely.
        let _ = self
            .stopped
            .recv_timeout(std::time::Duration::from_millis(500));
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
static NEXT: AtomicU64 = AtomicU64::new(1);
#[derive(Default, Clone, PartialEq)]
struct Content {
    text: String,
    files: Vec<String>,
    image: Option<Arc<Vec<u8>>>,
    html: Vec<u8>,
    rtf: Vec<u8>,
}
#[derive(Clone)]
struct Clip {
    id: u64,
    stamp: u64,
    pinned: bool,
    source: String,
    content: Arc<Content>,
    key: Arc<str>,
    size: usize,
}
impl Clip {
    fn new(data: Content, source: String) -> Self {
        let mut key = simplify(&data.text);
        for v in data.files.iter().chain(std::iter::once(&source)) {
            key.push(' ');
            key.push_str(&simplify(v))
        }
        let size = data.text.len()
            + data.files.iter().map(String::len).sum::<usize>()
            + data.image.as_ref().map_or(0, |v| v.len())
            + data.html.len()
            + data.rtf.len()
            + source.len()
            + 256;
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            stamp: now(),
            source,
            pinned: false,
            content: Arc::new(data),
            key: key.into(),
            size,
        }
    }
    fn kind(&self) -> usize {
        if self.content.image.is_some() {
            2
        } else if !self.content.files.is_empty() {
            3
        } else {
            1
        }
    }
    fn item(&self, cfg: &Config) -> Item {
        let d = &self.content;
        let mut title = if let Some(image) = &d.image {
            let (w, h) = native::dimensions(image).unwrap_or_default();
            format!("{}  {w} × {h}", cfg.text("Image", "Ảnh"))
        } else if let Some(path) = d.files.first() {
            let mut label = Path::new(path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if d.files.len() > 1 {
                label.push_str(&format!("  +{}", d.files.len() - 1))
            }
            label
        } else {
            d.text
                .trim_start()
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(130)
                .collect()
        };
        if self.pinned {
            title.insert_str(0, "★ ")
        }
        let dt = now().saturating_sub(self.stamp);
        let age = if dt < 60 {
            cfg.text("now", "vừa xong")
        } else if dt < 3600 {
            format!("{} {}", dt / 60, cfg.text("min", "phút"))
        } else if dt < 86400 {
            format!("{} {}", dt / 3600, cfg.text("h", "giờ"))
        } else {
            format!("{} {}", dt / 86400, cfg.text("d", "ngày"))
        };
        let detail = if cfg.mode == 0 {
            "Windows".into()
        } else if self.source.is_empty() {
            age
        } else {
            format!("{}  ·  {age}", self.source)
        };
        Item {
            id: self.id,
            pinned: self.pinned,
            text: d.text[..d.text.floor_char_boundary(16 * 1024)].to_owned(),
            files: d.files.clone(),
            image: d.image.clone(),
            row: Row {
                title,
                detail,
                symbol: 4,
                target: Target::Copy(String::new()),
            },
        }
    }
}
#[derive(Default)]
struct History(Vec<Clip>);
impl History {
    fn trim(&mut self, cfg: &Config, time: u64) {
        let (limit, max) = cfg.limits();
        let ttl = cfg.days.clamp(1, 3650) * 86400;
        let mut count = 0;
        let mut size = 0;
        self.0.sort_by_key(|c| !c.pinned);
        self.0.retain(|c| {
            if !c.pinned
                && ((cfg.mode == 2 && time.saturating_sub(c.stamp) >= ttl)
                    || count >= limit
                    || size + c.size > max)
            {
                return false;
            }
            count += 1;
            size += c.size;
            true
        });
    }
    fn insert(&mut self, mut new: Clip, cfg: &Config) -> bool {
        if let Some(i) = self.0.iter().position(|c| c.content == new.content) {
            let old = self.0.remove(i);
            new.id = old.id;
            new.pinned = old.pinned;
        }
        let id = new.id;
        self.0.insert(0, new);
        self.trim(cfg, now());
        self.0.iter().any(|c| c.id == id)
    }
    fn find(&self, q: &str, filter: usize, cfg: &Config) -> Vec<Item> {
        let norm = simplify(q);
        let words: Vec<_> = norm.split_whitespace().collect();
        let mut hits: Vec<_> = self
            .0
            .iter()
            .filter(|c| match filter {
                0 => true,
                4 => c.pinned,
                _ => c.kind() == filter,
            })
            .filter(|c| words.iter().all(|w| c.key.contains(w)))
            .collect();
        if !words.is_empty() {
            hits.sort_by_key(|c| (!c.key.starts_with(norm.trim()), !c.pinned))
        }
        hits.into_iter().map(|c| c.item(cfg)).collect()
    }
}
fn worker(
    hwnd: usize,
    rx: Receiver<Job>,
    out: Sender<Event>,
    epoch: Arc<AtomicU64>,
    latest: Arc<AtomicU64>,
    mut vault: vault::Store,
) {
    let notify = |e| {
        if out.send(e).is_ok() && hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as _, UPDATE, 0, 0);
            }
        }
    };
    let mut cfg = Config::default();
    let mut entries = History::default();
    let mut query = None;
    let mut loaded = false;
    let mut status = String::new();
    let mut safe = true;
    let _com = native::Apartment::init();
    while let Ok(job) = rx.recv() {
        let mut dirty = false;
        match job {
            Job::Stop => break,
            Job::Config(next, listener_failed) => {
                if cfg.mode != next.mode {
                    entries.0.clear();
                    loaded = false;
                    status.clear();
                    safe = true;
                    if next.mode == 2 {
                        if let Ok(hist) = vault.load() {
                            entries = hist;
                        } else {
                            safe = false;
                            status = next.text(
                                "Encrypted history unavailable. Original preserved.",
                                "Không mở được lịch sử mã hóa. Đã giữ bản gốc.",
                            );
                            notify(Event::Notice(status.clone()));
                        }
                    }
                }
                cfg = next;
                if safe {
                    status = if listener_failed {
                        cfg.text(
                            "Clipboard listener unavailable",
                            "Không thể theo dõi clipboard",
                        )
                    } else {
                        String::new()
                    };
                }
                if cfg.mode != 0 {
                    let n = entries.0.len();
                    entries.trim(&cfg, now());
                    dirty = n != entries.0.len();
                }
            }
            Job::Capture(seq, version) => {
                if !safe || !cfg.allows(&epoch, version) {
                    continue;
                }
                let Some(new) = native::capture(hwnd, seq, &cfg) else {
                    continue;
                };
                if !cfg.allows(&epoch, version) {
                    continue;
                }
                if !entries.insert(new, &cfg) {
                    notify(Event::Notice(
                        cfg.text("History limit reached", "Lịch sử đã đầy"),
                    ));
                    continue;
                }
                dirty = true;
            }
            Job::Search(ticket, text, filter, opening) => {
                if latest.load(Ordering::SeqCst) != ticket {
                    continue;
                }
                if cfg.mode == 0 && (opening || !loaded) {
                    let (hist, msg) = native::windows_history(&cfg);
                    entries = hist;
                    status = msg;
                    loaded = true;
                }
                if latest.load(Ordering::SeqCst) != ticket {
                    continue;
                }
                if cfg.mode == 2 {
                    let n = entries.0.len();
                    entries.trim(&cfg, now());
                    dirty = n != entries.0.len();
                }
                query = Some((ticket, text, filter));
            }
            Job::Close => {
                query = None;
                if cfg.mode == 0 {
                    entries.0.clear();
                    loaded = false
                }
                continue;
            }
            Job::Copy(id, plain, focus, ticket, sequence) => {
                if latest.load(Ordering::SeqCst) != ticket {
                    continue;
                }
                let result = entries.0.iter().find(|c| c.id == id).and_then(|c| {
                    native::copy(hwnd, &c.content, plain, sequence, || {
                        latest.load(Ordering::SeqCst) == ticket
                    })
                });
                if let Some(sequence) = result {
                    notify(Event::Copied(
                        ticket as usize,
                        focus.map(|f| f.with_sequence(sequence)),
                    ))
                } else {
                    notify(Event::Notice(cfg.text(
                        "Copy failed. Check the item and retry.",
                        "Không chép được. Kiểm tra mục và thử lại.",
                    )))
                }
                continue;
            }
            _ if cfg.mode == 0 => {
                notify(Event::Notice(cfg.text(
                    "Manage Windows history in Win + V",
                    "Quản lý lịch sử Windows bằng Win + V",
                )));
                continue;
            }
            _ if !safe => {
                notify(Event::Notice(cfg.text(
                  "Encrypted history unavailable. No changes made. Check the profile before retrying.",
                  "Kho mã hóa không khả dụng. Chưa thay đổi dữ liệu. Hãy kiểm tra hồ sơ."
                )));
                continue;
            }
            Job::Pin(id) => {
                if let Some(c) = entries.0.iter_mut().find(|c| c.id == id) {
                    c.pinned = !c.pinned;
                    dirty = true;
                }
            }
            Job::Delete(id) => {
                entries.0.retain(|c| c.id != id);
                dirty = true
            }
            Job::Clear(all) => {
                entries.0.retain(|c| !all && c.pinned);
                dirty = true
            }
        }
        if dirty {
            entries.trim(&cfg, now());
            if cfg.mode == 2 && safe && vault.save(&entries).is_err() {
                // Do not report a clear as successful or keep collecting after a failed commit.
                safe = false;
                entries.0.clear();
                status = cfg.text(
                    "Encrypted history update failed. Data may remain on disk. Capture suspended.",
                    "Cập nhật kho thất bại. Dữ liệu có thể còn trên ổ đĩa. Đã dừng thu thập.",
                );
                notify(Event::Notice(status.clone()));
            }
        }
        if let Some((id, text, filter)) = &query
            && latest.load(Ordering::SeqCst) == *id
        {
            let rows = entries.find(text, *filter, &cfg);
            if latest.load(Ordering::SeqCst) != *id {
                continue;
            }
            let msg = if !status.is_empty() {
                status.clone()
            } else if cfg.paused && cfg.mode != 0 {
                cfg.text("Paused", "Đã tạm dừng")
            } else {
                String::new()
            };
            notify(Event::Rows(*id as usize, rows, msg));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn clip(s: &str) -> Clip {
        Clip::new(
            Content {
                text: s.into(),
                ..Default::default()
            },
            "notepad.exe".into(),
        )
    }
    #[test]
    fn full_text_search_filters_and_exact_dedup() {
        let cfg = Config::default();
        let mut h = History::default();
        let a = "Title\r\nSecond line\r\nĐắk Lắk";
        for s in [a, "  x", "x", a] {
            assert!(h.insert(clip(s), &cfg))
        }
        assert_eq!(h.0.len(), 3);
        h.0[0].pinned = true;
        assert_eq!(h.find("dak notepad lak", 1, &cfg)[0].text, a);
        assert_eq!(h.find("", 4, &cfg).len(), 1);
        assert_eq!(h.find("dak", 2, &cfg).len(), 0);
        assert_eq!(h.find("", 3, &cfg).len(), 0);
    }
    #[test]
    fn limits_expiry_and_full_pinned_store() {
        let cfg = Config {
            mode: 2,
            limit: 2,
            days: 1,
            ..Default::default()
        };
        let mut h = History::default();
        h.insert(clip("old"), &cfg);
        h.insert(clip("pin"), &cfg);
        h.0[0].pinned = true;
        assert!(h.insert(clip("new"), &cfg));
        assert_eq!(h.0[1].content.text, "new");
        h.0[1].pinned = true;
        assert!(!h.insert(clip("other"), &cfg));
        h.0[1].pinned = false;
        h.trim(&cfg, now() + 86400);
        assert_eq!(h.0.len(), 1);
        assert_eq!(h.0[0].content.text, "pin");
    }
    #[test]
    fn privacy_source_filter() {
        let cfg = Config {
            ignore: "a.exe; Keeper, Secure.exe".into(),
            ..Default::default()
        };
        assert!(cfg.blocked(""));
        assert!(cfg.blocked("keeper.exe"));
        assert!(cfg.blocked("secure.EXE"));
        assert!(!cfg.blocked("notepad.exe"));
    }
    #[test]
    fn pause_and_epoch_invalidate_pending_captures() {
        let epoch = AtomicU64::new(12);
        let mut cfg = Config::default();
        assert!(!cfg.allows(&epoch, 12));
        cfg.mode = 1;
        assert!(cfg.allows(&epoch, 12));
        assert!(!cfg.allows(&epoch, 11));
        cfg.mode = 2;
        cfg.paused = true;
        assert!(!cfg.allows(&epoch, 12));
    }
    #[test]
    fn worker_forgets_stale_operations_and_persists_clear() {
        // No window, no OS clipboard or real profile access. Seed encrypted test records.
        let root = std::env::temp_dir().join(format!(
            "jarvis-worker-test-{}-{}",
            std::process::id(),
            now()
        ));
        std::fs::create_dir(&root).unwrap();
        let mut vault = vault::Store::new(root.clone());
        let mut pinned = clip("keep");
        pinned.pinned = true;
        vault.save(&History(vec![pinned, clip("discard")])).unwrap();
        let (tx, rx) = mpsc::channel();
        let (send, events) = mpsc::channel();
        let epoch = Arc::new(AtomicU64::new(2));
        let latest = Arc::new(AtomicU64::new(2));
        let task = std::thread::spawn(move || worker(0, rx, send, epoch, latest, vault));
        tx.send(Job::Config(
            Config {
                mode: 2,
                paused: true,
                ..Default::default()
            },
            false,
        ))
        .unwrap();
        tx.send(Job::Search(1, "old".into(), 0, false)).unwrap();
        tx.send(Job::Copy(1, false, None, 1, 0)).unwrap();
        tx.send(Job::Clear(false)).unwrap();
        tx.send(Job::Search(2, String::new(), 0, false)).unwrap();
        tx.send(Job::Stop).unwrap();
        task.join().unwrap();
        let Event::Rows(id, entries, _) = events.try_recv().unwrap() else {
            panic!("Unexpected stale event")
        };
        assert_eq!(id, 2);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].pinned);
        assert!(events.try_recv().is_err());
        let mut vault = vault::Store::new(root.clone());
        assert_eq!(vault.load().unwrap().0.len(), 1);
        vault.save(&History::default()).unwrap();
        std::fs::remove_file(root.join("index.dpapi")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn corrupted_history_survives_clear_and_reports_error() {
        let root = std::env::temp_dir().join(format!(
            "jarvis-corrupt-test-{}-{}",
            std::process::id(),
            now()
        ));
        std::fs::create_dir(&root).unwrap();
        let index = root.join("index.dpapi");
        std::fs::write(&index, b"bad").unwrap();
        let (tx, rx) = mpsc::channel();
        let (send, events) = mpsc::channel();
        tx.send(Job::Config(
            Config {
                mode: 2,
                paused: true,
                english: true,
                ..Default::default()
            },
            false,
        ))
        .unwrap();
        tx.send(Job::Clear(true)).unwrap();
        tx.send(Job::Stop).unwrap();
        worker(
            0,
            rx,
            send,
            Arc::new(AtomicU64::new(2)),
            Arc::new(AtomicU64::new(2)),
            vault::Store::new(root.clone()),
        );
        assert!(
            events
                .try_iter()
                .any(|e| matches!(e,Event::Notice(m) if m.contains("No changes made")))
        );
        assert_eq!(std::fs::read(&index).unwrap(), b"bad");
        std::fs::remove_file(index).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn synthetic_search_latency() {
        let cfg = Config::default();
        let h = History(
            (0..500)
                .map(|i| {
                    clip(&format!(
                        "test {i} data with tabs\tand Vietnamese tiếng Việt"
                    ))
                })
                .collect(),
        );
        let mut times = vec![];
        for _ in 0..40 {
            let t = std::time::Instant::now();
            let out = h.find("tieng viet", 1, &cfg);
            times.push(t.elapsed());
            assert_eq!(out.len(), 500)
        }
        times.sort();
        println!(
            "Clip model, 500 text results, 40 samples: p50={:?}, p95={:?}",
            times[19], times[37]
        );
    }
}
