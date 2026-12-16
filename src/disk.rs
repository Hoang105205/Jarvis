use crate::{Row, simplify, wide};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{Arc, RwLock, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    Storage::FileSystem::*,
};

pub fn drives() -> Vec<PathBuf> {
    let mut paths = vec![];
    let available = unsafe { GetLogicalDrives() };
    for n in 0..26u8 {
        if available & (1 << n) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + n) as char);
        if unsafe { GetDriveTypeW(wide(&root).as_ptr()) } == 3 {
            paths.push(root.into())
        }
    }
    paths
}
fn fingerprint(s: &str) -> u64 {
    s.bytes().fold(0, |a, b| a | 1u64 << (b % 64))
}
// All names for one directory share a single allocation. Offsets use UTF-8 bytes.
#[derive(Default)]
struct Listing {
    penalty: u8,
    bytes: String,
    rows: Vec<(u64, [u32; 4])>,
}
impl Listing {
    fn push(&mut self, name: &str, folder: bool) {
        let start = self.bytes.len() as u32;
        self.bytes.push_str(name);
        let key = self.bytes.len() as u32;
        let normalized = simplify(name);
        self.bytes.push_str(&normalized);
        let short = self.bytes.len() as u32;
        self.bytes.extend(
            normalized
                .split(|ch: char| !ch.is_alphanumeric())
                .filter_map(|w| w.chars().next()),
        );
        let end = self.bytes.len() as u32;
        self.rows.push((
            fingerprint(&normalized),
            [start, key, short, end | ((folder as u32) << 31)],
        ));
    }
    fn read(dir: &Path) -> Option<(Self, Vec<PathBuf>)> {
        let mut page = Self::default();
        let mut sub = vec![];
        for item in fs::read_dir(dir).ok()?.flatten() {
            let Ok(m) = item.metadata() else { continue };
            let flags = m.file_attributes();
            if flags & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                continue;
            }
            if m.is_dir() && flags & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
                sub.push(item.path())
            }
            if let Some(s) = item.file_name().to_str() {
                page.push(s, m.is_dir())
            }
        }
        Some((page, sub))
    }
}
#[derive(Default)]
pub struct Library {
    folders: HashMap<PathBuf, Listing>,
    pub count: usize,
    pub ready: bool,
}
pub type Shared = Arc<RwLock<Library>>;
#[derive(Clone)]
pub struct Query {
    pub text: String,
    pub only: u8,
    pub limit: usize,
    pub root: Option<PathBuf>,
    pub exact: bool,
    words: Vec<String>,
    formats: Vec<String>,
    bits: u64,
}
impl Query {
    pub fn new(value: &str) -> Self {
        let text = simplify(value.trim());
        let (formats, words): (Vec<_>, Vec<_>) = text
            .split_whitespace()
            .map(str::to_owned)
            .partition(|t| t.starts_with('.') && t.len() > 1);
        let bits = words.iter().map(|t| fingerprint(t)).fold(0, |a, b| a | b);
        Self {
            text,
            only: 0,
            limit: 40,
            root: None,
            exact: false,
            words,
            formats,
            bits,
        }
    }
    fn rank(&self, key: &str, short: &str, dir: bool) -> Option<u8> {
        if (self.only == 1 && dir) || (self.only == 2 && !dir) {
            return None;
        }
        if key == self.text {
            return Some(0);
        }
        if self.exact {
            return None;
        }
        if !self.formats.is_empty() && (dir || !self.formats.iter().any(|ext| key.ends_with(ext))) {
            return None;
        }
        if self.text == short {
            return Some(1);
        }
        if self
            .words
            .iter()
            .all(|w| key.contains(w) || short.starts_with(w))
        {
            return Some(if self.words.first().is_some_and(|t| key.starts_with(t)) {
                2
            } else {
                3
            });
        }
        None
    }
}
impl Library {
    fn replace(&mut self, path: PathBuf, mut page: Listing) {
        page.penalty = path
            .iter()
            .map(
                |part| match part.to_string_lossy().to_ascii_lowercase().as_str() {
                    "node_modules" | "plugins" | "extensions" | ".git" | "target"
                    | "$recycle.bin" => 6,
                    "windows" | "program files" | "program files (x86)" | "appdata" => 4,
                    _ => 0,
                },
            )
            .max()
            .unwrap_or(0);
        self.count += page.rows.len();
        if let Some(old) = self.folders.insert(path, page) {
            self.count -= old.rows.len()
        }
    }
    fn forget(&mut self, path: &Path) {
        self.folders.retain(|p, b| {
            if p.starts_with(path) {
                self.count -= b.rows.len();
                false
            } else {
                true
            }
        });
    }
    pub fn search(&self, query: &Query) -> Vec<Row> {
        self.ranked(query, None)
    }
    pub fn ranked(&self, query: &Query, boost: Option<&crate::ranking::Boost>) -> Vec<Row> {
        let mut best = std::collections::BinaryHeap::new();
        for (dir, page) in &self.folders {
            if query.root.as_ref().is_some_and(|p| !dir.starts_with(p)) {
                continue;
            }
            let scores = boost.and_then(|b| b.directory(dir));
            for &(signature, [begin, middle, tail, stop]) in &page.rows {
                if query.bits & signature != query.bits {
                    continue;
                }
                let folder = stop >> 31 == 1;
                let end = stop & 0x7fff_ffff;
                let key = &page.bytes[middle as usize..tail as usize];
                let alias = &page.bytes[tail as usize..end as usize];
                if let Some(level) = query.rank(key, alias, folder) {
                    let name = &page.bytes[begin as usize..middle as usize];
                    let rank = if level == 0 { 0 } else { level + page.penalty };
                    let document = !folder
                        && key.rsplit_once('.').is_some_and(|(_, ext)| {
                            matches!(
                                ext,
                                "pdf" | "docx" | "doc" | "xlsx" | "pptx" | "odt" | "rtf" | "txt"
                            )
                        });
                    let score = scores.and_then(|d| d.get(name)).copied().unwrap_or(0);
                    let hit = (
                        rank,
                        std::cmp::Reverse(score),
                        page.penalty,
                        !document,
                        key.len(),
                        name,
                        dir,
                        folder,
                    );
                    if best.len() < query.limit {
                        best.push(hit);
                    } else if best.peek().is_some_and(|worst| hit < *worst) {
                        *best.peek_mut().unwrap() = hit;
                    }
                }
            }
        }
        best.into_sorted_vec()
            .into_iter()
            .map(|(_, _, _, _, _, name, base, dir)| {
                Row::link(
                    name,
                    &base.to_string_lossy(),
                    if dir { 2 } else { 1 },
                    &base.join(name).to_string_lossy(),
                )
            })
            .collect()
    }
    pub fn documents(&self) -> Vec<PathBuf> {
        let mut docs = Vec::new();
        for (dir, list) in &self.folders {
            if dir.components().any(|s| {
                matches!(
                    s.as_os_str().to_str(),
                    Some(
                        "Windows"
                            | "Program Files"
                            | "Program Files (x86)"
                            | "node_modules"
                            | "target"
                    )
                )
            }) {
                continue;
            }
            for &(_, [a, b, c, d]) in &list.rows {
                if d >> 31 != 0 {
                    continue;
                }
                let key = &list.bytes[b as usize..c as usize];
                if supported(key) {
                    docs.push(dir.join(&list.bytes[a as usize..b as usize]))
                }
            }
        }
        docs
    }
}
fn supported(key: &str) -> bool {
    matches!(
        key.rsplit('.').next(),
        Some(
            "txt"
                | "md"
                | "log"
                | "rs"
                | "js"
                | "ts"
                | "html"
                | "csv"
                | "py"
                | "docx"
                | "pptx"
                | "xlsx"
                | "json"
                | "css"
                | "toml"
                | "java"
                | "cpp"
        )
    )
}
pub fn has_text(path: &Path, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let Ok(info) = path.symlink_metadata() else {
        return false;
    };
    if info.file_attributes() & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || info.len() > 8_388_608
    {
        return false;
    }
    let Ok(input) = fs::File::open(path) else {
        return false;
    };
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if !matches!(&*ext, "docx" | "pptx" | "xlsx") {
        let mut data = String::new();
        return input.take(4_194_304).read_to_string(&mut data).is_ok()
            && simplify(&data).contains(needle);
    }
    let Ok(mut office) = zip::ZipArchive::new(input) else {
        return false;
    };
    let mut budget = 8_388_608u64;
    for i in 0..office.len().min(1024) {
        let Ok(entry) = office.by_index(i) else {
            continue;
        };
        let n = entry.name();
        if !(n == "word/document.xml"
            || n == "xl/sharedStrings.xml"
            || n.starts_with("xl/worksheets/sheet")
            || n.starts_with("ppt/slides/slide"))
        {
            continue;
        }
        let mut xml = String::new();
        let ok = entry.take(budget).read_to_string(&mut xml);
        budget = budget.saturating_sub(xml.len() as u64);
        if ok.is_ok() {
            let mut markup = false;
            xml.retain(|c| {
                if c == '<' {
                    markup = true
                }
                let keep = !markup;
                if c == '>' {
                    markup = false
                }
                keep
            });
            if simplify(&xml).contains(needle) {
                return true;
            }
        }
        if budget == 0 {
            break;
        }
    }
    false
}
pub fn crawl(roots: Vec<PathBuf>, shelf: &Shared, mut progress: impl FnMut()) {
    let mut queue: VecDeque<_> = roots.into();
    let mut seen = HashSet::new();
    let mut batch = vec![];
    let mut last = Instant::now();
    while let Some(dir) = queue.pop_front() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        if let Some((page, sub)) = Listing::read(&dir) {
            queue.extend(sub);
            batch.push((dir, page));
        }
        if batch.len() >= 256 || last.elapsed() > Duration::from_millis(350) {
            let mut lib = shelf.write().unwrap();
            for (p, b) in batch.drain(..) {
                lib.replace(p, b)
            }
            drop(lib);
            if last.elapsed() > Duration::from_millis(350) {
                progress();
                last = Instant::now()
            }
        }
    }
    let mut lib = shelf.write().unwrap();
    for (p, b) in batch {
        lib.replace(p, b)
    }
}
enum Notice {
    Changed(PathBuf, u32),
    Reset,
}
fn watch(root: PathBuf, tx: mpsc::Sender<Notice>) {
    unsafe {
        let handle = CreateFileW(
            wide(&root.to_string_lossy()).as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_DELETE | FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE {
            return;
        }
        let mut buf = vec![0u32; 16384];
        'listen: loop {
            let mut len = 0;
            if ReadDirectoryChangesW(
                handle,
                buf.as_mut_ptr().cast(),
                65536,
                1,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME,
                &mut len,
                std::ptr::null_mut(),
                None,
            ) == 0
            {
                break;
            }
            if len == 0 {
                if tx.send(Notice::Reset).is_err() {
                    break;
                }
                continue;
            }
            let data = std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), len as usize);
            let mut pos = 0;
            while pos + 12 <= data.len() {
                let num = |off: usize| {
                    u32::from_le_bytes(data[pos + off..pos + off + 4].try_into().unwrap())
                };
                let step = num(0) as usize;
                let op = num(4);
                let n = num(8) as usize;
                let Some(bytes) = data.get(pos + 12..pos + 12 + n) else {
                    break;
                };
                let name = String::from_utf16_lossy(
                    &bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| u16::from_le_bytes([b[0], b[1]]))
                        .collect::<Vec<_>>(),
                );
                if tx.send(Notice::Changed(root.join(name), op)).is_err() {
                    break 'listen;
                }
                if step == 0 {
                    break;
                }
                pos += step;
            }
        }
        CloseHandle(handle);
    }
}
pub fn start(db: Shared, roots: Vec<PathBuf>, ping: impl Fn() + Send + 'static) -> impl Fn() {
    let (send, rx) = mpsc::channel();
    for root in roots.clone() {
        let tx = send.clone();
        thread::spawn(move || watch(root, tx));
    }
    thread::spawn(move || {
        let mut rebuild = true;
        loop {
            if rebuild {
                let mut first = roots.clone();
                if let Some(home) = std::env::var_os("USERPROFILE") {
                    let home = PathBuf::from(home);
                    let quick = [
                        "Desktop",
                        "Downloads",
                        "Documents",
                        "Pictures",
                        "Music",
                        "Videos",
                    ]
                    .map(|s| home.join(s));
                    first.splice(
                        0..0,
                        quick
                            .into_iter()
                            .filter(|p| roots.iter().any(|r| p.starts_with(r))),
                    );
                }
                crawl(first, &db, &ping);
                db.write().unwrap().ready = true;
                ping();
                rebuild = false;
            }
            let Ok(event) = rx.recv() else { break };
            thread::sleep(Duration::from_millis(140));
            let mut dirty = HashSet::new();
            let mut subtrees = vec![];
            for signal in std::iter::once(event).chain(rx.try_iter().take(4096)) {
                match signal {
                    Notice::Reset => {
                        rebuild = true;
                    }
                    Notice::Changed(p, op) => {
                        if let Some(parent) = p.parent()
                            && db.read().unwrap().folders.contains_key(parent)
                        {
                            dirty.insert(parent.to_owned());
                            if matches!(op, 2 | 4) && db.read().unwrap().folders.contains_key(&p) {
                                db.write().unwrap().forget(&p);
                            }
                            if matches!(op, 1 | 5)
                                && p.symlink_metadata()
                                    .is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x406 == 0)
                            {
                                subtrees.push(p)
                            }
                        }
                    }
                }
            }
            if rebuild {
                let old = std::mem::take(&mut *db.write().unwrap());
                drop(old);
                continue;
            }
            if dirty.is_empty() {
                continue;
            }
            for path in dirty {
                if let Some((list, _)) = Listing::read(&path) {
                    db.write().unwrap().replace(path, list)
                }
            }
            crawl(subtrees, &db, || {});
            ping();
        }
    });
    move || {
        let _ = send.send(Notice::Reset);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vietnamese_and_extensions() {
        let mut l = Library::default();
        let mut page = Listing::default();
        page.push("Đề án Hà Nội.pdf", false);
        page.push("Đề án.txt", false);
        page.push("Đề án", true);
        l.replace("D:\\".into(), page);
        assert_eq!(l.search(&Query::new("de an .pdf .xlsx")).len(), 1);
        assert_eq!(l.search(&Query::new("de an")).len(), 3);
    }
    #[test]
    fn prefer_personal_documents() {
        let mut l = Library::default();
        for (dir, name, folder) in [
            (r"C:\Program Files\App", "resume.svg", false),
            (r"D:\Editor\extensions", "resume.svg", false),
            (r"D:\Editor\plugins", "resume.txt", false),
            (r"D:\Artwork", "resume.svg", false),
            (r"D:\project\node_modules", "resume-cache", true),
            (r"D:\Documents", "Resume_Full.pdf", false),
        ] {
            let mut p = Listing::default();
            p.push(name, folder);
            l.replace(dir.into(), p);
        }
        let mut q = Query::new("resume");
        q.limit = 1;
        assert_eq!(l.search(&q)[0].title, "Resume_Full.pdf");
        assert_eq!(
            l.search(&Query::new("resume-cache"))[0].title,
            "resume-cache"
        );
    }
    #[test]
    fn monitor() {
        let root = std::env::temp_dir().join(format!("jarvis-monitor-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let db = Shared::default();
        let _keep = start(db.clone(), vec![root.clone()], || {});
        thread::sleep(Duration::from_millis(400));
        let path = root.join("độc đáo.txt");
        fs::write(&path, "Thử tìm nội dung").unwrap();
        let wait = |count| {
            for _ in 0..60 {
                if db.read().unwrap().count == count {
                    return;
                }
                thread::sleep(Duration::from_millis(50));
            }
            panic!("index timeout")
        };
        wait(1);
        assert!(has_text(&path, "noi dung"));
        let new = root.join("renamed.txt");
        fs::rename(&path, &new).unwrap();
        thread::sleep(Duration::from_millis(450));
        assert_eq!(db.read().unwrap().search(&Query::new("renamed")).len(), 1);
        fs::remove_file(new).unwrap();
        wait(0);
        let _ = fs::remove_dir(root);
    }
}

#[cfg(test)]
mod ranking_bench {
    use super::*;
    fn sample(n: usize) -> Library {
        let mut lib = Library::default();
        for d in 0..n / 100 {
            let mut page = Listing::default();
            for i in 0..100 {
                let name = match i % 5 {
                    0 => "Báo cáo",
                    1 => "Resume",
                    2 => "Invoices",
                    3 => "project",
                    _ => "landscape",
                };
                page.push(&format!("{name}-{d:05}-{i:02}.pdf"), false)
            }
            lib.replace(format!(r"D:\Personal\{d:05}").into(), page);
        }
        lib
    }
    #[test]
    fn learned_result_promoted_before_limit() {
        let lib = sample(1000);
        let mut v = serde_json::Value::Null;
        let q = Query::new("resume");
        let row = Row::link(
            "Resume-00009-96.pdf",
            "",
            1,
            r"D:\Personal\00009\Resume-00009-96.pdf",
        );
        assert!(!lib.search(&q).iter().any(|r| r.title == row.title));
        crate::ranking::record(&mut v, "resume", &row, 4, 1);
        let boost = crate::ranking::Boost::new(&v, "resume", 1);
        assert_eq!(lib.ranked(&q, Some(&boost))[0].title, row.title);
        assert!(
            lib.ranked(&Query::new("resume .txt"), Some(&boost))
                .is_empty()
        );
    }
    #[test]
    #[ignore = "synthetic timing run"]
    fn benchmark_lookup() {
        for n in [100_000, 500_000] {
            let lib = sample(n);
            let query = Query::new("resume");
            let mut elapsed = vec![];
            let mut top = String::new();
            let mut v = serde_json::Value::Null;
            for k in 0..500 {
                crate::ranking::record(
                    &mut v,
                    "test",
                    &Row::link("test", "", 1, &format!(r"D:\Personal\{k:05}\demo.pdf")),
                    4,
                    1,
                );
            }
            let needle = format!("Resume-{:05}-96.pdf", n / 100 - 1);
            let parent = format!(r"D:\Personal\{:05}", n / 100 - 1);
            crate::ranking::record(
                &mut v,
                "resume",
                &Row::link(&needle, &parent, 1, &format!(r"{parent}\{needle}")),
                4,
                1,
            );
            for i in 0..33 {
                let start = Instant::now();
                let boost = crate::ranking::Boost::new(&v, "resume", 1);
                let hits = lib.ranked(&query, Some(&boost));
                let t = start.elapsed().as_micros();
                if i >= 3 {
                    elapsed.push(t)
                }
                assert_eq!(hits.len(), 40);
                top = hits[0].title.clone();
            }
            assert_eq!(top, needle);
            elapsed.sort_unstable();
            println!(
                "n={n}, median={}us p95={}us top={top}",
                elapsed[14], elapsed[28]
            );
        }
    }
}
