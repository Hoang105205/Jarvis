//! Non-activating Quick Look. Only the decoder thread ever opens files.
use super::*;
use std::{
    collections::VecDeque,
    io::Read,
    os::windows::fs::MetadataExt,
    path::Path,
    sync::{Arc, Condvar, Mutex},
    time::SystemTime,
};
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
        ExifOrientationMode,
    },
    Storage::{
        FileProperties::{ThumbnailMode, ThumbnailOptions, ThumbnailType},
        StorageFile,
        Streams::{DataWriter, IRandomAccessStream, InMemoryRandomAccessStream},
    },
    core::{HSTRING, Interface, Result as WinResult},
};
const MAX_TEXT: usize = 256 * 1024;
const MAX_CACHE: usize = 48 * 1024 * 1024;
const READY: u32 = WM_APP + 122;
const W: i32 = 386;
const H: i32 = 492;

#[derive(Clone)]
pub enum Source {
    File(String),
    Files(Vec<String>),
    Text(String),
    Image(Arc<Vec<u8>>),
}
impl Source {
    fn title(&self, en: bool) -> String {
        match self {
            Self::File(s) => Path::new(s)
                .file_name()
                .map_or_else(|| s.clone(), |n| n.to_string_lossy().into_owned()),
            Self::Files(v) => format!("{} {}", v.len(), if en { "files" } else { "tệp" }),
            Self::Text(_) => if en { "Text" } else { "Văn bản" }.into(),
            Self::Image(_) => if en { "Image" } else { "Hình ảnh" }.into(),
        }
    }
}
struct Raster {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}
enum Content {
    Text(String),
    Bitmap(Raster),
}
struct Page {
    content: Content,
    info: String,
    pages: u32,
}
impl Page {
    fn text(s: impl Into<String>, info: impl Into<String>) -> Self {
        Self {
            content: Content::Text(s.into()),
            info: info.into(),
            pages: 1,
        }
    }
    fn bytes(&self) -> usize {
        match &self.content {
            Content::Bitmap(b) => b.pixels.len(),
            Content::Text(t) => t.len(),
        }
    }
}
#[derive(PartialEq)]
struct Key(String, SystemTime, u64, u32, bool);
#[derive(Default)]
struct Cache(VecDeque<(Key, Arc<Page>)>);
impl Cache {
    fn get(&mut self, key: &Key) -> Option<Arc<Page>> {
        let idx = self.0.iter().position(|(k, _)| k == key)?;
        let pair = self.0.remove(idx)?;
        let page = pair.1.clone();
        self.0.push_front(pair);
        Some(page)
    }
    fn put(&mut self, key: Key, page: Arc<Page>) {
        self.0.push_front((key, page));
        while self.0.len() > 48 || self.0.iter().map(|(_, p)| p.bytes()).sum::<usize>() > MAX_CACHE
        {
            self.0.pop_back();
        }
    }
}

fn size(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        format!("{:.1} MiB", bytes as f64 / 1048576.)
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.)
    } else {
        format!("{bytes} B")
    }
}
fn date(t: u64) -> String {
    unsafe {
        let time = FILETIME {
            dwLowDateTime: t as u32,
            dwHighDateTime: (t >> 32) as u32,
        };
        let mut local = FILETIME::default();
        let mut st = SYSTEMTIME::default();
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn FileTimeToLocalFileTime(src: *const FILETIME, dst: *mut FILETIME) -> i32;
            fn FileTimeToSystemTime(src: *const FILETIME, dst: *mut SYSTEMTIME) -> i32;
        }
        if FileTimeToLocalFileTime(&time, &mut local) == 0
            || FileTimeToSystemTime(&local, &mut st) == 0
        {
            return String::new();
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute
        )
    }
}
fn text_sample(raw: &[u8]) -> Option<String> {
    let s = if raw.starts_with(&[255, 254]) || raw.starts_with(&[254, 255]) {
        let conv = if raw[0] == 255 {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        };
        String::from_utf16_lossy(
            &raw[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| conv([c[0], c[1]]))
                .collect::<Vec<_>>(),
        )
    } else {
        let bytes = raw.strip_prefix(&[239, 187, 191]).unwrap_or(raw);
        let value = match std::str::from_utf8(bytes) {
            Ok(s) => s,
            Err(e) if e.error_len().is_none() => {
                std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()?
            }
            _ => return None,
        };
        value.to_string()
    };
    (!s.contains('\0')).then_some(s)
}

fn decode(stream: &IRandomAccessStream) -> WinResult<Raster> {
    let dec = BitmapDecoder::CreateAsync(stream)?.join()?;
    let (x, y) = (dec.PixelWidth()?, dec.PixelHeight()?);
    if x == 0 || y == 0 || u64::from(x) * u64::from(y) > 64_000_000 {
        return Err(windows::Win32::Foundation::E_INVALIDARG.into());
    }
    let scale = (880.0 / x.max(y) as f64).min(1.);
    let (w, h) = (
        ((x as f64 * scale).round() as u32).max(1),
        ((y as f64 * scale).round() as u32).max(1),
    );
    let trans = BitmapTransform::new()?;
    trans.SetScaledWidth(w)?;
    trans.SetScaledHeight(h)?;
    let pixels = dec
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Straight,
            &trans,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?
        .DetachPixelData()?;
    if pixels.len() != w as usize * h as usize * 4 {
        return Err(windows::Win32::Foundation::E_INVALIDARG.into());
    }
    let mut pixels = pixels.to_vec();
    for px in pixels.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        if a != 255 {
            for ch in &mut px[..3] {
                *ch = ((u32::from(*ch) * a + 247 * (255 - a)) / 255) as u8;
            }
        }
    }
    let (width, height) = if dec.OrientedPixelWidth()? != x {
        (h, w)
    } else {
        (w, h)
    };
    Ok(Raster {
        width: width as _,
        height: height as _,
        pixels,
    })
}
fn image(bytes: &[u8]) -> WinResult<Raster> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
    if let Some(header) = bmp_header(bytes) {
        writer.WriteBytes(&header)?;
    }
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    decode(&stream.cast()?)
}
fn bmp_header(data: &[u8]) -> Option<[u8; 14]> {
    if data.len() < 40 || !matches!(data[0..4], [40 | 52 | 56 | 108 | 124, 0, 0, 0]) {
        return None;
    }
    let header = data[0] as u32;
    let bpp = u16::from_le_bytes([data[14], data[15]]);
    let used = u32::from_le_bytes(data[32..36].try_into().ok()?);
    let entries = if used == 0 && bpp <= 8 {
        1 << bpp
    } else {
        used
    };
    let mask = if header == 40 && data[16] == 3 { 12 } else { 0 };
    let off = (14 + header + mask).checked_add(entries.checked_mul(4)?)?;
    let len = u32::try_from(data.len()).ok()?.checked_add(14)?;
    if off >= len {
        return None;
    }
    let mut out = [0u8; 14];
    out[..2].copy_from_slice(b"BM");
    out[2..6].copy_from_slice(&len.to_le_bytes());
    out[10..].copy_from_slice(&off.to_le_bytes());
    Some(out)
}

fn media(path: &str, pdf: bool, video: bool, index: u32) -> WinResult<(Raster, u32)> {
    let file =
        StorageFile::GetFileFromPathAsync(&HSTRING::from(path.replace('/', "\\")))?.join()?;
    if pdf {
        let doc = PdfDocument::LoadFromFileAsync(&file)?.join()?;
        let page = doc.GetPage(index)?;
        let stream = InMemoryRandomAccessStream::new()?;
        let opts = PdfPageRenderOptions::new()?;
        let sz = page.Size()?;
        if sz.Width >= sz.Height {
            opts.SetDestinationWidth(820)?
        } else {
            opts.SetDestinationHeight(820)?
        }
        page.RenderWithOptionsToStreamAsync(&stream, &opts)?
            .join()?;
        page.Close()?;
        stream.Seek(0)?;
        Ok((decode(&stream.cast()?)?, doc.PageCount()?))
    } else if video {
        let thumb = file
            .GetThumbnailAsync(ThumbnailMode::VideosView, 650, ThumbnailOptions::None)?
            .join()?;
        if thumb.Type()? != ThumbnailType::Image {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        Ok((decode(&thumb.cast()?)?, 1))
    } else {
        Ok((decode(&file.OpenReadAsync()?.join()?.cast()?)?, 1))
    }
}

fn load(src: &Source, idx: u32, en: bool, cache: &mut Cache) -> Arc<Page> {
    let lang = |a: &'static str, b: &'static str| if en { a } else { b };
    let clip = lang("Clipboard", "Bộ nhớ tạm");
    let path = match src {
        Source::Text(s) => {
            return Arc::new(Page::text(
                s[..s.floor_char_boundary(MAX_TEXT.min(s.len()))].replace('\0', "�"),
                if s.len() > MAX_TEXT {
                    lang("Excerpt", "Trích đoạn")
                } else {
                    clip
                },
            ));
        }
        Source::Files(v) => {
            return Arc::new(Page::text(
                v.iter().take(100).cloned().collect::<Vec<_>>().join("\n\n"),
                clip,
            ));
        }
        Source::Image(b) => {
            return Arc::new(match image(b) {
                Ok(bitmap) => Page {
                    content: Content::Bitmap(bitmap),
                    info: clip.into(),
                    pages: 1,
                },
                Err(_) => Page::text(lang("Unreadable image", "Không đọc được ảnh"), clip),
            });
        }
        Source::File(p) => p,
    };
    let p = Path::new(path);
    let error = |s| Arc::new(Page::text(s, path.clone()));
    if !p.is_absolute() || path.starts_with(['\\', '/']) || path[2..].contains(':') {
        return error(lang("Local preview only", "Chỉ xem trước tệp cục bộ"));
    }
    let root = wide(&format!("{}\\", &path[..2]));
    if !matches!(
        unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(root.as_ptr()) },
        2 | 3 | 5 | 6
    ) {
        return error(lang("Local preview only", "Chỉ xem trước tệp cục bộ"));
    }
    // Skip cloud placeholders, redirected files, and junctions to remote shares.
    let blocked = 0x400 | 0x1000 | 0x40000 | 0x400000;
    let parents: Vec<_> = p.ancestors().skip(1).collect();
    if parents.iter().rev().any(|dir| {
        !std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_attributes() & blocked == 0)
    }) {
        return error(lang(
            "Offline or redirected folder",
            "Thư mục ngoại tuyến hoặc chuyển hướng",
        ));
    }
    let Ok(meta) = std::fs::symlink_metadata(p) else {
        return error(lang("File unavailable", "Tệp không khả dụng"));
    };
    if meta.file_attributes() & blocked != 0 {
        return error(lang(
            "Offline or redirected file",
            "Tệp ngoại tuyến hoặc chuyển hướng",
        ));
    }
    let key = Key(
        path.clone(),
        meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        meta.len(),
        idx,
        en,
    );
    if let Some(item) = cache.get(&key) {
        return item;
    }
    let info = format!(
        "{}   ·   {}",
        size(meta.len()),
        date(meta.last_write_time())
    );
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let pdf = ext == "pdf";
    let video = matches!(ext.as_str(), "mp4" | "mov" | "webm" | "avi" | "mkv" | "wmv");
    let picture = matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "bmp" | "webp" | "gif" | "tiff"
    );
    let mut page = if meta.is_dir() {
        Page::text(path, lang("Folder", "Thư mục"))
    } else if pdf || video || picture {
        if !video && meta.len() > 128 * 1024 * 1024 {
            return error(lang("Too large for preview", "Tệp quá lớn để xem trước"));
        }
        match media(path, pdf, video, idx) {
            Ok((b, pages)) => Page {
                content: Content::Bitmap(b),
                info: if video {
                    format!("{}   ·   {}", lang("Thumbnail", "Ảnh thu nhỏ"), info)
                } else {
                    info
                },
                pages,
            },
            Err(e) => Page::text(
                if pdf && e.code().0 as u32 == 0x8007052b {
                    lang("Password required", "PDF có mật khẩu")
                } else if pdf {
                    lang("Cannot read this PDF", "Không đọc được PDF")
                } else {
                    lang(
                        "Media unavailable or missing codec",
                        "Không đọc được hoặc thiếu bộ giải mã",
                    )
                },
                info,
            ),
        }
    } else if matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "csv"
            | "json"
            | "toml"
            | "log"
            | "rs"
            | "py"
            | "js"
            | "jsx"
            | "ts"
            | "tsx"
            | "css"
            | "html"
            | "xml"
            | "yaml"
            | "yml"
            | "cpp"
            | "cs"
            | "c"
            | "h"
            | "go"
            | "java"
            | "sql"
            | "ps1"
            | "sh"
            | "ini"
            | "rtf"
    ) {
        let mut buf = Vec::new();
        let sample = std::fs::File::open(p)
            .and_then(|file| file.take(MAX_TEXT as u64).read_to_end(&mut buf))
            .ok()
            .and_then(|_| text_sample(&buf));
        Page::text(
            sample.unwrap_or_else(|| {
                lang("Unsupported text encoding", "Không hỗ trợ bảng mã này").into()
            }),
            if meta.len() > MAX_TEXT as u64 {
                format!("{}   ·   {}", lang("Excerpt", "Trích đoạn"), info)
            } else {
                info
            },
        )
    } else {
        Page::text(
            format!(
                "{}\n\n{}\n\nCtrl + Enter  ·  {}",
                ext.to_uppercase(),
                path,
                lang("Show in Explorer", "Mở vị trí")
            ),
            info,
        )
    };
    if let Content::Text(s) = &mut page.content
        && s.is_empty()
    {
        *s = lang("Empty file", "Tệp trống").into();
    }
    let value = Arc::new(page);
    cache.put(key, value.clone());
    value
}

type Job = (u64, Arc<Source>, u32, bool);
#[derive(Default)]
struct Slot {
    next: Option<Job>,
    ready: Option<(u64, Arc<Page>)>,
    generation: u64,
    closed: bool,
}
type Queue = Arc<(Mutex<Slot>, Condvar)>;
fn worker(queue: Queue, hwnd: usize) {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }
    let mut cache = Cache::default();
    let (lock, wake) = &*queue;
    loop {
        let mut slot = lock.lock().unwrap();
        while slot.next.is_none() && !slot.closed {
            slot = wake.wait(slot).unwrap();
        }
        if slot.closed {
            return;
        }
        let id = slot.generation;
        let (mut slot, _) = wake
            .wait_timeout_while(slot, Duration::from_millis(80), |s| {
                s.generation == id && !s.closed
            })
            .unwrap();
        if slot.closed {
            return;
        }
        if slot.generation != id {
            continue;
        }
        let Some((id, src, index, en)) = slot.next.take() else {
            continue;
        };
        drop(slot);
        let page = load(&src, index, en, &mut cache);
        let mut slot = lock.lock().unwrap();
        if slot.generation == id && !slot.closed {
            slot.ready = Some((id, page));
            unsafe {
                PostMessageW(hwnd as _, READY, 0, 0);
            }
        }
    }
}

struct Preview {
    hwnd: HWND,
    pending: Option<(i32, i32, i32)>,
    queue: Queue,
    active: Option<Arc<Source>>,
    current: Option<Arc<Page>>,
    title: String,
    index: u32,
    count: u32,
    night: bool,
    en: bool,
}
impl Preview {
    fn request(&mut self) {
        self.current = None;
        let (lock, wake) = &*self.queue;
        let mut s = lock.lock().unwrap();
        s.ready = None;
        s.generation += 1;
        s.next = self
            .active
            .as_ref()
            .map(|src| (s.generation, src.clone(), self.index, self.en));
        wake.notify_one();
    }
    fn pages(&self) -> u32 {
        if let Some(p) = &self.current
            && let Content::Text(t) = &p.content
        {
            return text_pages(t).len() as u32;
        }
        self.count
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        self.queue.0.lock().unwrap().closed = true;
        self.queue.1.notify_one();
    }
}
thread_local! {static STATE: RefCell<Option<Preview>>=const{RefCell::new(None)};}
pub fn visible() -> bool {
    STATE.with_borrow(|p| p.as_ref().is_some_and(|v| v.active.is_some()))
}

pub unsafe fn under_pointer() -> bool {
    let mut p = POINT::default();
    if GetCursorPos(&mut p) == 0 {
        return false;
    }
    let dest = WindowFromPoint(p);
    STATE.with_borrow(|state| state.as_ref().is_some_and(|v| v.hwnd == dest))
}
pub unsafe fn hide() {
    close(false)
}
pub unsafe fn fade() {
    close(true)
}
unsafe fn close(animated: bool) {
    if let Some(hwnd) = STATE.with_borrow_mut(|p| {
        let v = p.as_mut()?;
        v.pending = None;
        let old = v.current.take();
        v.active = None;
        v.request();
        if animated {
            v.current = old;
        } else {
            v.title.clear();
        }
        Some(v.hwnd)
    }) {
        KillTimer(hwnd, 72);
        if animated {
            preview_motion::dismiss(hwnd)
        } else {
            preview_motion::stop(hwnd)
        }
    }
}
pub unsafe fn step(delta: i32) {
    if let Some(hwnd) = STATE.with_borrow_mut(|p| {
        let v = p.as_mut()?;
        let i = v
            .index
            .saturating_add_signed(delta)
            .min(v.pages().saturating_sub(1));
        if i == v.index {
            return None;
        }
        v.index = i;
        if !matches!(
            v.current.as_deref().map(|p| &p.content),
            Some(Content::Text(_))
        ) {
            v.request()
        }
        Some(v.hwnd)
    }) {
        InvalidateRect(hwnd, null(), 0);
    }
}

fn placement(rect: RECT, work: RECT) -> (i32, i32) {
    let x = if rect.right + W + 10 <= work.right {
        rect.right + 10
    } else if rect.left - W - 10 >= work.left {
        rect.left - W - 10
    } else {
        rect.right - W - 4
    };
    (
        x.clamp(work.left, (work.right - W).max(work.left)),
        rect.top.clamp(work.top, (work.bottom - H).max(work.top)),
    )
}

fn fit(rect: RECT, work: RECT, hover: bool) -> Option<(i32, i32, i32, i32, i32)> {
    let right = work.right - rect.right - 10;
    let left = rect.left - work.left - 10;
    let space = right.max(left);
    if space < 240 {
        if hover {
            return None;
        }
        let (x, y) = placement(rect, work);
        return Some((x, y, W, H, 0));
    }
    let width = W.min(space).min(((work.bottom - work.top) * W / H).max(1));
    let height = width * H / W;
    let (x, side) = if right >= width {
        (rect.right + 10, 1)
    } else {
        (rect.left - 10 - width, -1)
    };
    Some((
        x,
        rect.top
            .clamp(work.top, (work.bottom - height).max(work.top)),
        width,
        height,
        side,
    ))
}
pub unsafe fn show(owner: HWND, source: Source, night: bool, en: bool, hover: bool) {
    if STATE.with_borrow(Option::is_none) {
        let class = wide("Jarvis.HuyHoangLuu.QuickLook.v3");
        let module = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            class.as_ptr(),
            wide("Quick Look").as_ptr(),
            WS_POPUP,
            0,
            0,
            W,
            H,
            owner,
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let q = Queue::default();
        let send = q.clone();
        let id = hwnd as usize;
        std::thread::spawn(move || worker(send, id));
        STATE.set(Some(Preview {
            hwnd,
            pending: None,
            queue: q,
            active: None,
            current: None,
            title: String::new(),
            index: 0,
            count: 1,
            night,
            en,
        }));
    }
    let hwnd = STATE.with_borrow_mut(|p| {
        let v = p.as_mut().unwrap();
        v.title = source.title(en);
        v.active = Some(Arc::new(source));
        v.index = 0;
        v.count = 1;
        v.en = en;
        v.night = night;
        v.request();
        v.hwnd
    });
    let mut rect = RECT::default();
    GetWindowRect(owner, &mut rect);
    let rgn = CreateRectRgn(0, 0, 0, 0);
    if GetWindowRgn(owner, rgn) > 1 {
        let mut bounds = RECT::default();
        GetRgnBox(rgn, &mut bounds);
        rect.right = rect.left + bounds.right;
    }
    DeleteObject(rgn);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    GetMonitorInfoW(
        MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
        &mut info,
    );
    let Some((x, y, width, height, side)) = fit(rect, info.rcWork, hover) else {
        hide();
        return;
    };
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    if client.right != width || GetWindowRgnBox(hwnd, &mut client) == 0 {
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            width,
            height,
            SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE,
        );
        let radius = 36 * width / W;
        let r = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius);
        if SetWindowRgn(hwnd, r, 0) == 0 {
            DeleteObject(r);
        }
    }
    // Avoid a loading label flashing before a fast decode.
    STATE.with_borrow_mut(|s| s.as_mut().unwrap().pending = Some((x, y, side)));
    if IsWindowVisible(hwnd) != 0 || SetTimer(hwnd, 72, 180, None) == 0 {
        reveal(hwnd);
    }
}
unsafe fn reveal(hwnd: HWND) {
    KillTimer(hwnd, 72);
    if let Some((x, y, side)) = STATE.with_borrow_mut(|s| s.as_mut()?.pending.take()) {
        preview_motion::open(hwnd, x, y, side);
    }
    InvalidateRect(hwnd, null(), 0);
}

unsafe extern "system" fn window_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if w == 72 => reveal(h),
        WM_TIMER if w == 71 => preview_motion::tick(h),
        WM_SHOWWINDOW if w == 0 => {
            STATE.with_borrow_mut(|p| {
                if let Some(v) = p
                    && v.active.is_none()
                {
                    v.current = None;
                    v.title.clear();
                }
            });
            return DefWindowProcW(h, msg, w, l);
        }
        READY => {
            STATE.with_borrow_mut(|p| {
                if let Some(v) = p
                    && let Some((_, page)) = v.queue.0.lock().unwrap().ready.take()
                {
                    v.count = page.pages;
                    v.current = Some(page);
                }
            });
            if STATE.with_borrow(|s| {
                s.as_ref()
                    .is_some_and(|v| v.current.is_some() && v.active.is_some())
            }) {
                reveal(h);
            }
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as _,
        WM_MOUSEWHEEL => step(if w as i32 > 0 { -1 } else { 1 }),
        WM_LBUTTONUP => {
            let mut client = RECT::default();
            GetClientRect(h, &mut client);
            let (x, y) = (
                l as i16 as i32 * W / client.right.max(1),
                (l >> 16) as i16 as i32 * H / client.bottom.max(1),
            );
            if x > W - 50 && y < 50 {
                hide()
            } else if y > H - 50 && x > W - 132 {
                step(if x > W - 46 { 1 } else { -1 })
            }
        }
        WM_CLOSE => hide(),
        WM_DESTROY => STATE.set(None),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let out = BeginPaint(h, &mut ps);
            STATE.with_borrow(|p| {
                if let Some(v) = p {
                    draw(out, v)
                }
            });
            EndPaint(h, &ps);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}

// Wrap to bounded chunks so GDI only measures the current screen of text.
fn text_pages(t: &str) -> Vec<&str> {
    let mut start = 0;
    let mut chunks = vec![];
    let (mut line, mut col) = (0, 0);
    for (i, c) in t.char_indices() {
        if c == '\n' {
            line += 1;
            col = 0
        } else {
            col += if c == '\t' {
                8
            } else if c as u32 > 0x2fff {
                2
            } else {
                1
            };
            if col >= 37 {
                line += 1;
                col = 0
            }
        }
        if line >= 18 {
            let end = i + c.len_utf8();
            chunks.push(&t[start..end]);
            start = end;
            line = 0;
        }
    }
    if start < t.len() || chunks.is_empty() {
        chunks.push(&t[start..]);
    }
    chunks
}
unsafe fn draw(out: HDC, v: &Preview) {
    let dc = CreateCompatibleDC(out);
    let bitmap = CreateCompatibleBitmap(out, W, H);
    let prev = SelectObject(dc, bitmap);
    let save = SaveDC(dc);
    let color = |a: u32, b: u32| (if v.night { b } else { a }).swap_bytes() >> 8;
    let bg = color(0xf9f9fa, 0x25262a);
    let edge = color(0xdcdce0, 0x44454a);
    let fg = color(0x172339, 0xecf1ff);
    let muted = color(0x555861, 0xbfc1c7);
    let accent = color(0x1256bb, 0xabdaff);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SelectObject(dc, GetStockObject(DC_BRUSH));
    SetDCBrushColor(dc, edge);
    Rectangle(dc, 0, 0, W + 1, H + 1);
    SetDCBrushColor(dc, bg);
    RoundRect(dc, 1, 1, W, H, 36, 36);
    SetDCBrushColor(dc, edge);
    for y in [53, H - 48] {
        Rectangle(dc, 1, y, W, y + 2);
    }
    SetBkMode(dc, TRANSPARENT as i32);
    let bold = view::face(17, 600, false);
    let small = view::face(14, 400, false);
    let mono = CreateFontW(
        -15,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        4,
        0,
        wide("Consolas").as_ptr(),
    );
    let line = |[left, top, right, bottom]: [i32; 4], s: &str, font, ink, flags| {
        SelectObject(dc, font);
        SetTextColor(dc, ink);
        let mut rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        DrawTextW(dc, wide(s).as_ptr(), -1, &mut rect, DT_NOPREFIX | flags)
    };
    let single = DT_END_ELLIPSIS | DT_VCENTER | DT_SINGLELINE;
    line([19, 0, W - 54, 53], &v.title, bold, fg, single);
    line([W - 48, 0, W - 6, 53], "×", bold, muted, single | DT_CENTER);
    if let Some(page) = &v.current {
        let total = v.pages();
        match &page.content {
            Content::Text(t) => {
                let pages = text_pages(t);
                let content = pages.get(v.index as usize).copied().unwrap_or_default();
                line(
                    [19, 69, W - 18, H - 58],
                    content,
                    if v.title.ends_with(".rs")
                        || v.title.ends_with(".js")
                        || v.title.ends_with(".py")
                    {
                        mono
                    } else {
                        small
                    },
                    fg,
                    DT_WORDBREAK | DT_EDITCONTROL | DT_EXPANDTABS,
                );
            }
            Content::Bitmap(b) => {
                let scale = ((W - 32) as f64 / b.width as f64)
                    .min((H - 126) as f64 / b.height as f64)
                    .min(1.);
                let (w, h) = (
                    (b.width as f64 * scale).round().max(1.) as i32,
                    (b.height as f64 * scale).round().max(1.) as i32,
                );
                let mut info = BITMAPINFO::default();
                info.bmiHeader.biSize = 40;
                info.bmiHeader.biWidth = b.width;
                info.bmiHeader.biHeight = -b.height;
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                SetStretchBltMode(dc, HALFTONE);
                StretchDIBits(
                    dc,
                    (W - w) / 2,
                    (H + 4 - h) / 2,
                    w,
                    h,
                    0,
                    0,
                    b.width,
                    b.height,
                    b.pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            }
        }
        line(
            [18, H - 48, if total > 1 { W - 124 } else { W - 16 }, H],
            &page.info,
            small,
            muted,
            single,
        );
        if total > 1 {
            line(
                [W - 125, H - 48, W - 93, H],
                "‹",
                bold,
                accent,
                single | DT_CENTER,
            );
            line(
                [W - 99, H - 48, W - 38, H],
                &format!("{}/{}", v.index + 1, total),
                small,
                fg,
                single | DT_CENTER,
            );
            line(
                [W - 45, H - 48, W - 8, H],
                "›",
                bold,
                accent,
                single | DT_CENTER,
            );
        }
    } else {
        line(
            [10, 50, W - 10, H - 50],
            if v.en { "Loading…" } else { "Đang tải…" },
            small,
            muted,
            single | DT_CENTER,
        );
    }
    let mut client = RECT::default();
    GetClientRect(v.hwnd, &mut client);
    if client.right > 0 && client.right < W {
        SetStretchBltMode(out, HALFTONE);
        SetBrushOrgEx(out, 0, 0, null_mut());
        StretchBlt(
            out,
            0,
            0,
            client.right,
            client.bottom,
            dc,
            0,
            0,
            W,
            H,
            SRCCOPY,
        );
    } else {
        BitBlt(out, 0, 0, W, H, dc, 0, 0, SRCCOPY);
    }
    RestoreDC(dc, save);
    SelectObject(dc, prev);
    for obj in [mono, bold, small, bitmap] {
        DeleteObject(obj);
    }
    DeleteDC(dc);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_hits_and_source_rejection() {
        let file =
            std::env::temp_dir().join(format!("jarvis-preview-{}-t.txt", std::process::id()));
        std::fs::write(&file, "sample").unwrap();
        let src = Source::File(file.to_str().unwrap().into());
        let mut cache = Cache::default();
        let a = load(&src, 0, true, &mut cache);
        let b = load(&src, 0, true, &mut cache);
        std::fs::remove_file(file).unwrap();
        assert!(matches!(&a.content, Content::Text(t) if t == "sample"));
        assert!(Arc::ptr_eq(&a, &b));
        let missing = load(&src, 0, true, &mut cache);
        assert!(!Arc::ptr_eq(&missing, &a));
        let remote = load(
            &Source::File(r"\\example.invalid\example\file.txt".into()),
            0,
            true,
            &mut cache,
        );
        assert!(matches!(&remote.content, Content::Text(t) if t=="Local preview only"));
    }
    #[test]
    fn clipped_text_and_unicode() {
        assert_eq!(text_sample(&[255, 254, 65, 0, 10, 0]).unwrap(), "A\n");
        assert_eq!(text_sample(&[254, 255, 0, 65]).unwrap(), "A");
        assert!(text_sample(&[0, 0, 1]).is_none());
        let long = "Báo cáo tiếng Việt 🦀\r\n".repeat(2500);
        let pages = text_pages(&long);
        assert!(pages.len() > 50);
        assert_eq!(pages.concat(), long);
    }
    #[test]
    fn compact_preview_fits_beside_results() {
        let r = RECT {
            left: 336,
            top: 350,
            right: 1030,
            bottom: 730,
        };
        let work = RECT {
            left: 0,
            top: 0,
            right: 1366,
            bottom: 728,
        };
        let (x, y, w, h, _) = fit(r, work, true).unwrap();
        assert!(x >= r.right && x + w <= work.right && y + h <= work.bottom);
        assert!(
            fit(
                RECT {
                    left: 20,
                    right: 1200,
                    ..r
                },
                work,
                true
            )
            .is_none()
        );
    }
    #[test]
    fn placement_inside_work_area() {
        let work = RECT {
            left: -1920,
            top: -100,
            right: 0,
            bottom: 980,
        };
        for x in [-1920, -1050, -695] {
            let (a, b) = placement(
                RECT {
                    left: x,
                    right: x + 694,
                    top: 650,
                    bottom: 1030,
                },
                work,
            );
            assert!(a >= work.left && a + W <= work.right && b + H <= work.bottom);
        }
    }
    #[test]
    fn image_decoder_and_invalid_clip() {
        unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            )
            .ok()
            .unwrap();
        }
        let b = image(include_bytes!("../assets/Jarvis.png")).unwrap();
        assert!((1..=880).contains(&b.width) && b.height > 0);
        assert!(image(b"unknown").is_err());
        let mut dib = [0u8; 44];
        dib[..16].copy_from_slice(&[40, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 24, 0]);
        dib[40..44].copy_from_slice(&[10, 20, 30, 0]);
        assert_eq!(&image(&dib).unwrap().pixels[..3], &[10, 20, 30]);
        unsafe {
            windows::Win32::System::Com::CoUninitialize();
        }
    }
    #[test]
    fn pdf_can_turn_pages() {
        unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            )
            .ok()
            .unwrap();
        }
        let mut buf = String::from("%PDF-1.4\n");
        let mut table = String::from("xref\n0 5\n0000000000 65535 f \n");
        for (i, obj) in [
            "/Type /Catalog /Pages 2 0 R",
            "/Type /Pages /Kids [3 0 R 4 0 R] /Count 2",
            "/Type /Page /Parent 2 0 R /MediaBox [0 0 120 200] /Resources << >>",
            "/Type /Page /Parent 2 0 R /MediaBox [0 0 200 120] /Resources << >>",
        ]
        .iter()
        .enumerate()
        {
            table += &format!("{:010} 00000 n \n", buf.len());
            buf += &format!("{} 0 obj\n<< {} >>\nendobj\n", i + 1, obj);
        }
        let offset = buf.len();
        buf += &table;
        buf += &format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{offset}\n%%EOF\n");
        let path = std::env::temp_dir().join(format!("jarvis-preview-{}.pdf", std::process::id()));
        std::fs::write(&path, buf).unwrap();
        let file = path.to_str().unwrap();
        let a = media(file, true, false, 0);
        let b = media(file, true, false, 1);
        if std::env::var_os("JARVIS_PREVIEW_TIMINGS").is_some() {
            let png = path.with_extension("png");
            let txt = path.with_extension("txt");
            std::fs::write(&png, include_bytes!("../assets/Jarvis.png")).unwrap();
            std::fs::write(&txt, "File preview\n".repeat(2048)).unwrap();
            for item in [&path, &txt, &png] {
                let src = Source::File(item.to_str().unwrap().into());
                let mut times = Vec::new();
                for n in 0..35 {
                    let now = std::time::Instant::now();
                    let result = load(&src, 0, true, &mut Cache::default());
                    let us = now.elapsed().as_micros();
                    if item == &txt {
                        assert!(
                            matches!(&result.content,Content::Text(t) if t.starts_with("File preview"))
                        );
                    } else {
                        assert!(matches!(result.content, Content::Bitmap(_)));
                    }
                    if n >= 5 {
                        times.push(us);
                    }
                }
                times.sort_unstable();
                eprintln!(
                    "preview {:?} {} bytes fresh cache median {} p95 {} us",
                    item.extension().unwrap(),
                    item.metadata().unwrap().len(),
                    times[15],
                    times[28]
                );
            }
            let mut cache = Cache::default();
            for i in 0..102 {
                let file = [&png, &path, &txt][i % 3];
                let _ = load(
                    &Source::File(file.to_str().unwrap().into()),
                    0,
                    true,
                    &mut cache,
                );
            }
            std::fs::remove_file(txt).unwrap();
            std::fs::remove_file(png).unwrap();
        }
        let _ = std::fs::remove_file(path);
        let (first, count) = a.unwrap();
        assert_eq!(count, 2);
        assert!(first.height > first.width);
        let (second, _) = b.unwrap();
        assert!(second.width > second.height);
        unsafe {
            windows::Win32::System::Com::CoUninitialize();
        }
    }
}
#[test]
fn render_quick_look_sample() {
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            W,
            H,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        let dc = CreateCompatibleDC(null_mut());
        let mut info = BITMAPINFO::default();
        let mut raw = null_mut();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = W;
        info.bmiHeader.biHeight = -H;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
        assert!(!bitmap.is_null());
        let original = SelectObject(dc, bitmap);
        let page = Page::text(
            "Launch review\n\nThursday, 10:00 AM\nDesign studio, second floor\n\nBefore the meeting\n\n• Check the final print proof.\n• Confirm the delivery address.\n• Bring both paper samples.\n\nGửi bản thiết kế trước thứ Sáu nhé.",
            "Text document    216 B",
        );
        let v = Preview {
            hwnd,
            pending: None,
            queue: Queue::default(),
            active: None,
            current: Some(Arc::new(page)),
            title: "Launch notes.txt".into(),
            index: 0,
            count: 1,
            night: false,
            en: true,
        };
        draw(dc, &v);
        GdiFlush();
        let mut bytes = vec![0u8; 54];
        bytes[..2].copy_from_slice(b"BM");
        for (i, n) in [
            (2, W * H * 4 + 54),
            (10, 54),
            (14, 40),
            (18, W),
            (22, -H),
            (26, 0x200001),
        ] {
            bytes[i..i + 4].copy_from_slice(&n.to_le_bytes());
        }
        bytes.extend_from_slice(std::slice::from_raw_parts(
            raw.cast::<u8>(),
            (W * H * 4) as usize,
        ));
        assert!(bytes[54..].as_chunks::<4>().0.iter().any(|p| p[0] < 100));
        std::fs::write("target/quick-look.bmp", bytes).unwrap();
        SelectObject(dc, original);
        DeleteObject(bitmap);
        DeleteDC(dc);
        DestroyWindow(hwnd);
    }
}
