use jarvis::Row;
use std::{
    collections::HashSet,
    path::Path,
    sync::{
        Arc, Mutex,
        mpsc::{SyncSender, sync_channel},
    },
    thread,
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const UPDATE: u32 = WM_APP + 123;

type Pending = Vec<(String, bool)>;

#[derive(Default)]
struct Mailbox {
    // At most one queued scan and one completed response. Never hold this
    // lock across filesystem access, even when a volume is offline.
    pending: Option<Pending>,
    ready: Option<HashSet<String>>,
}

pub struct Availability {
    mailbox: Arc<Mutex<Mailbox>>,
    wake: SyncSender<()>,
    missing: HashSet<String>,
}
impl Availability {
    pub fn new(h: HWND) -> Self {
        let hwnd = h as usize;
        let (wake, rx) = sync_channel(1);
        let mailbox = Arc::new(Mutex::new(Mailbox::default()));
        let worker = mailbox.clone();
        thread::spawn(move || {
            'next: while rx.recv().is_ok() {
                let Some(paths) = worker.lock().unwrap().pending.take() else {
                    continue;
                };
                let mut missing = HashSet::new();
                for (path, directory) in paths {
                    if worker.lock().unwrap().pending.is_some() {
                        continue 'next;
                    }
                    let ok = Path::new(&path)
                        .metadata()
                        .is_ok_and(|m| m.is_dir() == directory);
                    if !ok {
                        missing.insert(path);
                    }
                }
                {
                    let mut state = worker.lock().unwrap();
                    if state.pending.is_some() {
                        continue;
                    }
                    state.ready = Some(missing);
                }
                if hwnd != 0 {
                    unsafe {
                        PostMessageW(hwnd as _, UPDATE, 0, 0);
                    }
                }
            }
        });
        Self {
            mailbox,
            wake,
            missing: HashSet::new(),
        }
    }

    pub fn request(&mut self, rows: &[Row]) {
        let paths: Pending = rows
            .iter()
            .filter_map(|r| Some((r.file_path()?.to_owned(), r.symbol == 2)))
            .collect();
        self.missing.retain(|p| paths.iter().any(|(q, _)| p == q));
        {
            let mut state = self.mailbox.lock().unwrap();
            state.ready = None;
            state.pending = Some(paths);
        }
        // A queued wakeup already services the most recent request.
        let _ = self.wake.try_send(());
    }

    pub fn receive(&mut self) {
        if let Some(answer) = self.mailbox.lock().unwrap().ready.take() {
            self.missing = answer;
        }
    }

    pub fn missing(&self, row: &Row) -> bool {
        row.file_path().is_some_and(|p| self.missing.contains(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{Duration, Instant},
    };

    fn wait(scan: &mut Availability) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while scan.mailbox.lock().unwrap().ready.is_none() {
            assert!(Instant::now() < deadline, "shelf scan timed out");
            thread::sleep(Duration::from_millis(5));
        }
        scan.receive();
    }

    #[test]
    fn same_name_elsewhere_never_substituted_and_reconnect_recovers() {
        let root = std::env::temp_dir().join(format!("jarvis-shelf-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let other = root.join("thư mục");
        fs::create_dir(&other).unwrap();
        let a = root.join("CV.txt");
        let b = other.join("CV.txt");
        fs::write(&a, b"fixture").unwrap();
        let present = Row::link("CV.txt", "", 1, &a.to_string_lossy());
        let absent = Row::link("CV.txt", "", 1, &b.to_string_lossy());
        let rows = [present, absent];
        let mut scan = Availability::new(std::ptr::null_mut());
        scan.request(&rows);
        wait(&mut scan);
        assert!(!scan.missing(&rows[0]));
        assert!(scan.missing(&rows[1]));
        fs::rename(&a, &b).unwrap();
        for _ in 0..128 {
            scan.request(&rows[1..]);
        }
        scan.request(&rows);
        wait(&mut scan);
        assert!(scan.missing(&rows[0]));
        assert!(!scan.missing(&rows[1]));
        scan.request(&[]);
        wait(&mut scan);
        assert!(scan.missing.is_empty());
        fs::remove_file(b).unwrap();
        fs::remove_dir(other).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
