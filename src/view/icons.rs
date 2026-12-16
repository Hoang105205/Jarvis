use super::*;
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel},
};

// Load only installed app shortcuts. Shell handlers never run on the UI thread.
struct Icon(usize);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            if self.0 != 0 {
                DestroyIcon(self.0 as _);
            }
        }
    }
}
struct Apps {
    tx: SyncSender<String>,
    rx: Receiver<(String, Icon)>,
    entries: HashMap<String, Option<Icon>>,
}
impl Apps {
    fn new() -> Self {
        let (tx, jobs) = sync_channel::<String>(20);
        let (done, rx): (Sender<(String, Icon)>, _) = channel();
        std::thread::spawn(move || unsafe {
            use windows_sys::Win32::System::Com::*;
            let initialized = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
            for path in jobs {
                let mut info = SHFILEINFOW::default();
                let name = wide(&path.replace('/', "\\"));
                let mut pidl = null_mut();
                let shell = path.starts_with("shell:AppsFolder\\");
                if shell {
                    SHParseDisplayName(name.as_ptr(), null_mut(), &mut pidl, 0, null_mut());
                }
                if !shell || !pidl.is_null() {
                    SHGetFileInfoW(
                        if shell { pidl.cast() } else { name.as_ptr() },
                        0,
                        &mut info,
                        size_of::<SHFILEINFOW>() as _,
                        SHGFI_ICON | SHGFI_LARGEICON | if shell { SHGFI_PIDL } else { 0 },
                    );
                }
                if !pidl.is_null() {
                    CoTaskMemFree(pidl.cast());
                }
                if done.send((path, Icon(info.hIcon as usize))).is_err() {
                    break;
                }
                let hwnd = FindWindowW(wide(CLASS).as_ptr(), wide("Jarvis").as_ptr());
                if !hwnd.is_null() {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            if initialized {
                CoUninitialize();
            }
        });
        Self {
            tx,
            rx,
            entries: HashMap::new(),
        }
    }
    fn get(&mut self, path: &str) -> usize {
        for (key, icon) in self.rx.try_iter() {
            self.entries.insert(key, Some(icon));
        }
        if let Some(v) = self.entries.get(path) {
            return v.as_ref().map_or(0, |i| i.0);
        }
        if self.entries.len() >= 128 {
            self.entries.retain(|_, v| v.is_none())
        }
        if self.tx.try_send(path.into()).is_ok() {
            self.entries.insert(path.into(), None);
        }
        0
    }
}
thread_local! {static APPS:RefCell<Apps>=RefCell::new(Apps::new());}

impl Canvas {
    unsafe fn gradient(&self, x: i32, y: i32, top: u32, bottom: u32) {
        // Rounded 36px tile with a continuous vertical colour ramp.
        for i in 0..72 {
            let d = (20.0_f64 - (i.min(71 - i) as f64 + 0.5)).max(0.);
            let inset = (20. - (400. - d * d).sqrt()).round() as i32;
            let channel = |shift: u32| {
                (((top >> shift) & 255) * (71 - i) + ((bottom >> shift) & 255) * i) / 71
            };
            SetDCBrushColor(
                self.dc,
                bgr(channel(16) << 16 | channel(8) << 8 | channel(0)),
            );
            let yy = y * 2 + i as i32;
            let rect = RECT {
                left: x * 2 + inset,
                top: yy,
                right: x * 2 + 72 - inset,
                bottom: yy + 1,
            };
            FillRect(self.dc, &rect, GetStockObject(DC_BRUSH));
        }
    }
    pub(super) unsafe fn badge(&self, x: i32, y: i32, row: &Row) {
        let white = 0xffffff;
        let rect = |a, b, w, h, r, c| self.box_at([x + a, y + b, w, h], r, bgr(c));
        let poly = |pts: &[(i32, i32)], c| {
            let pts: Vec<_> = pts
                .iter()
                .map(|(a, b)| POINT {
                    x: 2 * (x + a),
                    y: 2 * (y + b),
                })
                .collect();
            SetDCBrushColor(self.dc, bgr(c));
            Polygon(self.dc, pts.as_ptr(), pts.len() as _);
        };
        if let Target::Open(path) = &row.target
            && row.symbol == 0
            && (path.as_bytes().get(1) == Some(&b':') || path.starts_with("shell:AppsFolder\\"))
        {
            let icon = APPS.with(|v| v.borrow_mut().get(path));
            if icon != 0 {
                DrawIconEx(
                    self.dc,
                    2 * x + 4,
                    2 * y + 4,
                    icon as _,
                    64,
                    64,
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
                return;
            }
        }
        match row.symbol {
            0 => {
                self.gradient(x, y, 0x9383ff, 0x5842ce);
                for a in [7, 20] {
                    for b in [7, 20] {
                        rect(a, b, 9, 9, 4, white);
                    }
                }
            }
            1 => {
                let ext = row
                    .title
                    .rsplit_once('.')
                    .map(|(_, s)| s.to_ascii_lowercase())
                    .unwrap_or_default();
                let (color, label) = match ext.as_str() {
                    "pdf" => (0xd73547, "PDF"),
                    "csv" => (0x088963, "CSV"),
                    "xls" | "xlsx" => (0x088963, "XLS"),
                    "doc" | "docx" | "rtf" => (0x2965d2, "DOC"),
                    "ppt" | "pptx" => (0xe15b23, "PPT"),
                    "rar" => (0xa66a17, "RAR"),
                    "7z" => (0xa66a17, "7Z"),
                    "gz" => (0xa66a17, "GZ"),
                    "zip" => (0xa66a17, "ZIP"),
                    "png" | "jpg" | "jpeg" | "svg" | "gif" | "webp" | "ico" | "bmp" => {
                        (0x9742c9, "IMG")
                    }
                    "mp3" | "wav" | "flac" => (0xdf366e, "♫"),
                    "mp4" | "mov" | "avi" => (0x7747bc, "▶"),
                    "js" | "ts" | "rs" | "py" | "json" | "html" | "css" | "cpp" | "go" | "jsx"
                    | "tsx" => (0x286387, "</>"),
                    "exe" | "msi" => (0x355888, "APP"),
                    "txt" | "md" => (0x596982, "TXT"),
                    _ => (0x607088, ""),
                };
                poly(&[(6, 1), (23, 1), (32, 10), (32, 35), (6, 35)], 0xa6b5cc);
                poly(&[(7, 2), (22, 2), (31, 11), (31, 34), (7, 34)], 0xfdfefe);
                poly(&[(22, 1), (32, 11), (22, 11)], 0xc4d4ed);
                for (b, w) in [(10, 8), (14, 15), (18, 12)] {
                    rect(11, b, w, 1, 1, 0xa1b3cb)
                }
                if !label.is_empty() {
                    rect(2, 18, 28, 15, 6, color);
                    self.text([2 + x, 18 + y, 28, 15], label, self.tiny, white, true)
                }
            }
            2 => {
                rect(0, 4, 16, 14, 7, 0x2686e2);
                rect(0, 8, 36, 24, 7, 0x2686e2);
                rect(3, 11, 30, 13, 4, 0xe2f5ff);
                rect(0, 13, 36, 20, 7, 0x45acf7);
                rect(0, 13, 36, 4, 5, 0x70cdff);
                for i in 0..15 {
                    rect(0, 15 + i, 36, 1, 1, 0x66caff - 0x030200 * i as u32);
                }
            }
            4 => {
                self.gradient(x, y, 0x32cfb1, 0x048580);
                rect(9, 8, 18, 22, 5, white);
                rect(12, 6, 12, 6, 5, 0x08998d);
                rect(14, 6, 8, 4, 3, white);
                for (b, w) in [(16, 12), (20, 12), (24, 7)] {
                    rect(12, b, w, 1, 1, 0x119889)
                }
            }
            _ => {
                let (a, b, glyph) = match &row.target {
                    Target::Open(v) if v == "ms-settings:bluetooth" => {
                        (0x52adfc, 0x1460c6, "\u{e702}")
                    }
                    Target::Open(v) if v.ends_with("wifi") => (0x52adfc, 0x1460c6, "\u{e701}"),
                    Target::Open(v) if v.ends_with(":sound") => (0xf575a1, 0xca387b, "\u{e767}"),
                    Target::Command("lock") => (0x8396af, 0x415068, "\u{e72e}"),
                    Target::Command("off" | "quit" | "restart") => (0xff7968, 0xc5264b, "\u{e7e8}"),
                    Target::Command("settings" | "control") => (0x8699b5, 0x43506a, "\u{e713}"),
                    Target::Command("empty" | "recycle") => (0x8699b5, 0x43506a, "\u{e74d}"),
                    Target::Command("scan") => (0x52adfc, 0x1460c6, "\u{e721}"),
                    _ if row.symbol == 5 => (0x57c6fe, 0x1363d8, "\u{e774}"),
                    _ if row.symbol == 6 => (0x8594b9, 0x35476b, "\u{e8ef}"),
                    _ => (0xffb751, 0xee5b24, ""),
                };
                self.gradient(x, y, a, b);
                if glyph.is_empty() {
                    poly(
                        &[(20, 5), (8, 20), (16, 20), (14, 31), (28, 15), (20, 15)],
                        white,
                    )
                } else {
                    self.text([x, y, 36, 36], glyph, self.sign, white, true)
                }
            }
        }
    }
}
