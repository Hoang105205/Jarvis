use super::*;
use jarvis::wide;
use std::{
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GlobalFree, HGLOBAL},
    System::{Com::*, Memory::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
const TEXT: u32 = 13;
const FILES: u32 = 15;
const DIB: u32 = 8;
const MARK: &str = "Jarvis.InternalCopy.v3";
pub(super) struct Apartment(bool);
impl Apartment {
    pub fn init() -> Self {
        // Windows 10's Clipboard activation factory requires an STA (0x8000001D on MTA).
        // This dedicated worker stays separate from the UI and preview threads.
        let sta = Self(unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0 });
        // The windows crate caches agile imaging factories for process lifetime.
        // Keep the shared MTA alive across STA teardown and later Quick Look work.
        static IMAGING: std::sync::Once = std::sync::Once::new();
        IMAGING.call_once(|| unsafe {
            let mut cookie = null_mut();
            CoIncrementMTAUsage(&mut cookie);
        });
        sta
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}
fn format(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) }
}
fn process(pid: u32) -> String {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return String::new();
        }
        let mut buf = [0; 2048];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
            .rsplit('\\')
            .next()
            .unwrap_or_default()
            .to_string()
    }
}
struct Open;
impl Open {
    fn try_lock(hwnd: usize) -> Option<Self> {
        for ms in [0, 5, 10, 25, 50] {
            if ms > 0 {
                std::thread::sleep(Duration::from_millis(ms))
            }
            if unsafe { OpenClipboard(hwnd as _) } != 0 {
                return Some(Self);
            }
        }
        None
    }
    fn read(&self, fmt: u32, max: usize) -> Option<Vec<u8>> {
        unsafe {
            if fmt == 0 || IsClipboardFormatAvailable(fmt) == 0 {
                return None;
            }
            let mem = GetClipboardData(fmt);
            if mem.is_null() {
                return None;
            }
            let len = GlobalSize(mem);
            if len == 0 || len > max {
                return None;
            }
            let p = GlobalLock(mem);
            if p.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(p.cast::<u8>(), len).to_vec();
            GlobalUnlock(mem);
            Some(bytes)
        }
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
fn utf16(bytes: &[u8]) -> Option<String> {
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|v| *v != 0);
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .ok()
}
fn file_list(b: &[u8]) -> Option<Vec<String>> {
    let start = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
    if start < 20 || b.get(16) == Some(&0) {
        return None;
    }
    let mut files = vec![];
    let mut chunk = b.get(start..)?;
    loop {
        let idx = chunk.as_chunks::<2>().0.iter().position(|p| *p == [0, 0])? * 2;
        if idx == 0 {
            break;
        }
        let file = utf16(&chunk[..idx])?;
        if !Path::new(&file).is_absolute() || files.len() >= 512 {
            return None;
        }
        files.push(file);
        chunk = &chunk[idx + 2..]
    }
    (!files.is_empty()).then_some(files)
}
fn make_list(files: &[String]) -> Vec<u8> {
    let mut b = vec![0; 20];
    b[0] = 20;
    b[16] = 1;
    for f in files {
        b.extend(wide(f).into_iter().flat_map(u16::to_le_bytes))
    }
    b.extend([0, 0]);
    b
}
pub(super) fn dimensions(b: &[u8]) -> Option<(u32, u32)> {
    let field = |i| Some(i32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if field(0)? != 40 || field(16)? != 0 || field(32)? != 0 || b.get(12..14)? != [1, 0] {
        return None;
    }
    let w = field(4)? as u32;
    let h = field(8)?.unsigned_abs();
    let bits = u16::from_le_bytes(b.get(14..16)?.try_into().ok()?);
    if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) || !matches!(bits, 24 | 32) {
        return None;
    }
    let stride = (w as usize * bits as usize).div_ceil(32) * 4;
    if 40 + stride * h as usize > b.len() {
        return None;
    }
    Some((w, h))
}
pub(super) fn capture(hwnd: usize, seq: u32, cfg: &Config) -> Option<Clip> {
    unsafe {
        let _guard = Open::try_lock(hwnd)?;
        if GetClipboardSequenceNumber() != seq {
            return None;
        }
        let owner = GetClipboardOwner();
        let mut pid = 0;
        if !owner.is_null() {
            GetWindowThreadProcessId(owner, &mut pid);
        }
        if pid == GetCurrentProcessId() {
            return None;
        }
        let source = process(pid);
        if cfg.blocked(&source) {
            return None;
        }
        for f in [
            MARK,
            "ExcludeClipboardContentFromMonitorProcessing",
            "Clipboard Viewer Ignore",
            "DisableClipboardHistory",
            "Password",
            "KeePassXC",
        ] {
            if IsClipboardFormatAvailable(format(f)) != 0 {
                return None;
            }
        }
        let allowed = format("CanIncludeInClipboardHistory");
        if IsClipboardFormatAvailable(allowed) != 0
            && _guard.read(allowed, 64)?.get(..4)? != [1, 0, 0, 0]
        {
            return None;
        }
        let mut d = Content::default();
        if IsClipboardFormatAvailable(FILES) != 0 {
            d.files = file_list(&_guard.read(FILES, MB)?)?;
        } else if IsClipboardFormatAvailable(TEXT) != 0 {
            d.text = utf16(&_guard.read(TEXT, MB)?)?;
            if d.text.trim().is_empty() {
                return None;
            }
            d.html = _guard.read(format("HTML Format"), MB).unwrap_or_default();
            d.rtf = _guard
                .read(format("Rich Text Format"), MB)
                .unwrap_or_default();
        } else {
            let image = _guard.read(DIB, MAX_IMAGE)?;
            dimensions(&image)?;
            d.image = Some(Arc::new(image))
        }
        drop(_guard);
        if GetClipboardSequenceNumber() != seq {
            return None;
        }
        Some(Clip::new(d, source))
    }
}
struct Packet(u32, HGLOBAL);
impl Drop for Packet {
    fn drop(&mut self) {
        if !self.1.is_null() {
            unsafe {
                GlobalFree(self.1);
            }
        }
    }
}
impl Packet {
    fn prepare(fmt: u32, bytes: &[u8]) -> Option<Self> {
        if fmt == 0 || bytes.is_empty() {
            return None;
        }
        unsafe {
            let block = Self(fmt, GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len()));
            if block.1.is_null() {
                return None;
            }
            let ptr = GlobalLock(block.1);
            if ptr.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast(), bytes.len());
            GlobalUnlock(block.1);
            Some(block)
        }
    }
}
pub(super) fn copy(
    hwnd: usize,
    d: &Content,
    plain: bool,
    sequence: u32,
    current: impl Fn() -> bool,
) -> Option<u32> {
    let mut packets = vec![];
    if !d.text.is_empty() {
        let bytes: Vec<u8> = wide(&d.text)
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect();
        packets.push(Packet::prepare(TEXT, &bytes)?);
        if !plain {
            for (fmt, bytes) in [("HTML Format", &d.html), ("Rich Text Format", &d.rtf)] {
                if !bytes.is_empty() {
                    packets.push(Packet::prepare(format(fmt), bytes)?)
                }
            }
        }
    } else if plain {
        return None;
    } else if let Some(image) = &d.image {
        packets.push(Packet::prepare(DIB, image)?)
    } else if !d.files.is_empty() {
        if d.files
            .iter()
            .any(|p| p.starts_with("\\\\") || !Path::new(p).exists())
        {
            return None;
        }
        packets.push(Packet::prepare(FILES, &make_list(&d.files))?);
        packets.push(Packet::prepare(
            format("Preferred DropEffect"),
            &1u32.to_le_bytes(),
        )?);
    } else {
        return None;
    }
    packets.push(Packet::prepare(format(MARK), &1u32.to_le_bytes())?);
    let guard = Open::try_lock(hwnd)?;
    unsafe {
        if !current()
            || GetClipboardSequenceNumber() != sequence
            || GetForegroundWindow() != hwnd as HWND
            || EmptyClipboard() == 0
        {
            return None;
        }
        for mut packet in packets {
            if SetClipboardData(packet.0, packet.1).is_null() {
                return None;
            }
            packet.1 = null_mut();
        }
        let seq = GetClipboardSequenceNumber();
        drop(guard);
        Some(seq)
    }
}
// WinRT can marshal stream callbacks back to this STA. A blocking join
// without a message pump can deadlock even on a tiny in-memory bitmap.
macro_rules! await_sta {
    ($operation:expr) => {{
        let op = $operation;
        (|| {
            let start = std::time::Instant::now();
            while op.Status()?.0 == 0 {
                if start.elapsed() > Duration::from_secs(3) {
                    let _ = op.Cancel();
                    return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                        0x800705b4_u32 as i32,
                    )));
                }
                unsafe {
                    let mut msg = MSG::default();
                    if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    } else if op.Status()?.0 == 0 {
                        MsgWaitForMultipleObjectsEx(0, null(), 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                    }
                }
            }
            op.GetResults()
        })()
    }};
}
// Keep original resolution for re-copy. Only the menu renderer downsamples.
fn history_bitmap(stream: &windows::Storage::Streams::IRandomAccessStream) -> Option<Vec<u8>> {
    use windows::Graphics::Imaging::*;
    if stream.Size().ok()? > MAX_IMAGE as u64 {
        return None;
    }
    let decoder = await_sta!(BitmapDecoder::CreateAsync(stream).ok()?).ok()?;
    let (w, h) = (
        decoder.OrientedPixelWidth().ok()?,
        decoder.OrientedPixelHeight().ok()?,
    );
    if !(1..=16384).contains(&w)
        || !(1..=16384).contains(&h)
        || 40 + w as usize * h as usize * 4 > MAX_IMAGE
    {
        return None;
    }
    let pixels = await_sta!(
        decoder
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Bgra8,
                BitmapAlphaMode::Straight,
                &BitmapTransform::new().ok()?,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::DoNotColorManage,
            )
            .ok()?
    )
    .ok()?
    .DetachPixelData()
    .ok()?;
    if pixels.len() != w as usize * h as usize * 4 {
        return None;
    }
    let mut dib = vec![0; 40];
    for (at, value) in [
        (0, 40),
        (4, w),
        (8, h),
        (12, 0x00200001),
        (20, pixels.len() as u32),
    ] {
        dib[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    dib.reserve_exact(pixels.len());
    for line in pixels.chunks_exact(w as usize * 4).rev() {
        dib.extend_from_slice(line);
    }
    Some(dib)
}
fn read_bitmap(
    content: &windows::ApplicationModel::DataTransfer::DataPackageView,
) -> Option<Vec<u8>> {
    use windows::core::Interface;
    let reference = await_sta!(content.GetBitmapAsync().ok()?).ok()?;
    let stream = await_sta!(reference.OpenReadAsync().ok()?).ok()?;
    history_bitmap(&stream.cast().ok()?)
}
pub(super) fn windows_history(cfg: &Config) -> (History, String) {
    use windows::ApplicationModel::DataTransfer::{
        Clipboard, ClipboardHistoryItemsResultStatus as Status,
    };
    let mut entries = History::default();
    let result = Clipboard::GetHistoryItemsAsync().and_then(|future| await_sta!(future));
    let status = match result.and_then(|res| Ok((res.Status()?, res))) {
        Ok((Status::Success, res)) => {
            let Ok(items) = res.Items() else {
                return (
                    entries,
                    cfg.text(
                        "Cannot list Windows history",
                        "Không thể lấy danh sách lịch sử Windows",
                    ),
                );
            };
            let mut failed = false;
            let mut remaining = 96 * MB;
            for item in items {
                let Ok(content) = item.Content() else {
                    failed = true;
                    continue;
                };
                if content
                    .Contains(&windows::core::HSTRING::from("Bitmap"))
                    .unwrap_or(false)
                {
                    if remaining > 0
                        && let Some(image) = read_bitmap(&content)
                        && image.len() <= remaining
                    {
                        remaining -= image.len();
                        entries.0.push(Clip::new(
                            Content {
                                image: Some(Arc::new(image)),
                                ..Default::default()
                            },
                            "Windows".into(),
                        ));
                        continue;
                    }
                    failed = true;
                }
                match content.Contains(&windows::core::HSTRING::from("Text")) {
                    Ok(false) => continue,
                    Err(_) => {
                        failed = true;
                        continue;
                    }
                    Ok(true) => {}
                }
                if let Ok(text) = content.GetTextAsync().and_then(|a| await_sta!(a))
                    && text.len() <= MB / 2
                {
                    let text = text.to_string_lossy();
                    if !text.trim().is_empty() {
                        entries.0.push(Clip::new(
                            Content {
                                text,
                                ..Default::default()
                            },
                            "Windows".to_owned(),
                        ))
                    }
                } else {
                    failed = true;
                }
            }
            if entries.0.is_empty() && failed {
                cfg.text(
                    "Could not load Windows clipboard items",
                    "Không tải được nội dung từ lịch sử Windows",
                )
            } else if entries.0.is_empty() {
                cfg.text(
                    "No text or images in Windows history",
                    "Chưa có văn bản hoặc ảnh trong lịch sử Windows",
                )
            } else {
                String::new()
            }
        }
        Ok((Status::ClipboardHistoryDisabled, _)) => {
            cfg.text("Windows history off · Win + V", "Lịch sử tắt · Win + V")
        }
        Ok((Status::AccessDenied, _)) => cfg.text(
            "Windows history access denied",
            "Bị từ chối truy cập lịch sử Windows",
        ),
        Err(e) => format!(
            "{} (0x{:08X})",
            cfg.text(
                "Cannot read Windows history",
                "Không thể đọc lịch sử Windows"
            ),
            e.code().0
        ),
        _ => cfg.text(
            "Cannot read Windows history",
            "Không thể đọc lịch sử Windows",
        ),
    };
    (entries, status)
}

#[derive(Clone, Copy, Default)]
pub struct Focus {
    window: usize,
    control: usize,
    pid: u32,
    sequence: u32,
}
impl Focus {
    pub fn capture() -> Self {
        unsafe {
            let w = GetForegroundWindow();
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(w, &mut pid);
            let mut info = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as _,
                ..Default::default()
            };
            if thread == 0
                || pid == GetCurrentProcessId()
                || GetGUIThreadInfo(thread, &mut info) == 0
            {
                return Self::default();
            }
            Self {
                window: w as _,
                control: info.hwndFocus as _,
                pid,
                sequence: 0,
            }
        }
    }
    pub(super) fn with_sequence(mut self, seq: u32) -> Self {
        self.sequence = seq;
        self
    }
    fn matches(&self, current: Self, sequence: u32) -> bool {
        self.pid != 0
            && self.control != 0
            && self.sequence != 0
            && self.pid == current.pid
            && self.window == current.window
            && self.control == current.control
            && self.sequence == sequence
    }
    fn elevated(self) -> bool {
        use windows_sys::Win32::Security::*;
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, self.pid);
            if process.is_null() {
                return true;
            }
            let mut token = null_mut();
            let ok = OpenProcessToken(process, TOKEN_QUERY, &mut token);
            CloseHandle(process);
            if ok == 0 {
                return true;
            }
            let mut result = TOKEN_ELEVATION::default();
            let mut len = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&raw mut result).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut len,
            );
            CloseHandle(token);
            ok == 0 || result.TokenIsElevated != 0
        }
    }
    pub fn finish(self, hwnd: HWND) {
        let window = hwnd as usize;
        std::thread::spawn(move || {
            if !self.try_paste() {
                unsafe {
                    PostMessageW(window as _, super::UPDATE, 1, 0);
                }
            }
        });
    }
    fn try_paste(&self) -> bool {
        let exe = process(self.pid).to_ascii_lowercase();
        if self.elevated()
            || exe.is_empty()
            || [
                "cmd.exe",
                "powershell.exe",
                "pwsh.exe",
                "conhost.exe",
                "windowsterminal.exe",
                "wezterm-gui.exe",
                "alacritty.exe",
                "mintty.exe",
                "wsl.exe",
                "bash.exe",
            ]
            .contains(&exe.as_str())
        {
            return false;
        }
        unsafe {
            for _ in 0..35 {
                let current = Self::capture();
                if current.pid == 0 || !self.matches(current, GetClipboardSequenceNumber()) {
                    return false;
                }
                if [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_RETURN]
                    .iter()
                    .all(|k| GetAsyncKeyState(*k as i32) >= 0)
                {
                    let key = |v, flags| INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: v,
                                dwFlags: flags,
                                ..Default::default()
                            },
                        },
                    };
                    let keys = [
                        key(VK_CONTROL, 0),
                        key(VK_V, 0),
                        key(VK_V, KEYEVENTF_KEYUP),
                        key(VK_CONTROL, KEYEVENTF_KEYUP),
                    ];
                    if !self.matches(Self::capture(), GetClipboardSequenceNumber())
                        || IsClipboardFormatAvailable(format(MARK)) == 0
                    {
                        return false;
                    }
                    return SendInput(4, keys.as_ptr(), size_of::<INPUT>() as _) == 4;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bitmap_stream_preserves_size_and_orientation() {
        use windows::{Storage::Streams::*, core::Interface};
        std::thread::spawn(|| {
            let _apartment = Apartment::init();
            let stream = InMemoryRandomAccessStream::new().unwrap();
            let writer =
                DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0).unwrap()).unwrap();
            let mut bmp = vec![0u8; 54];
            bmp[..2].copy_from_slice(b"BM");
            for (at, n) in [
                (2, 62u32),
                (10, 54),
                (14, 40),
                (18, 1),
                (22, 2),
                (26, 0x00180001),
            ] {
                bmp[at..at + 4].copy_from_slice(&n.to_le_bytes());
            }
            bmp.extend([10, 20, 30, 0, 40, 50, 60, 0]);
            writer.WriteBytes(&bmp).unwrap();
            await_sta!(writer.StoreAsync().unwrap()).unwrap();
            writer.DetachStream().unwrap();
            stream.Seek(0).unwrap();
            let dib = history_bitmap(&stream.cast().unwrap()).unwrap();
            assert_eq!(dimensions(&dib), Some((1, 2)));
            assert_eq!(&dib[40..43], &[10, 20, 30]);
            assert_eq!(&dib[44..47], &[40, 50, 60]);
        })
        .join()
        .unwrap();
    }
    #[test]
    fn clipboard_worker_uses_sta() {
        std::thread::spawn(|| {
            let apartment = Apartment::init();
            assert!(apartment.0);
            let (mut kind, mut qualifier) = (0, 0);
            assert!(unsafe { CoGetApartmentType(&mut kind, &mut qualifier) } >= 0);
            assert!(matches!(kind, APTTYPE_STA | APTTYPE_MAINSTA));
        })
        .join()
        .unwrap();
    }
    #[test]
    #[ignore = "requires an interactive Windows account with history enabled, checks metadata only"]
    fn windows_history_metadata_on_worker() {
        use windows::ApplicationModel::DataTransfer::{
            Clipboard, ClipboardHistoryItemsResultStatus,
        };
        std::thread::spawn(|| {
            let _apartment = Apartment::init();
            let result = await_sta!(Clipboard::GetHistoryItemsAsync().unwrap()).unwrap();
            assert_eq!(
                result.Status().unwrap(),
                ClipboardHistoryItemsResultStatus::Success
            );
            let items = result.Items().unwrap();
            let count = items.Size().unwrap();
            for format in ["Text", "Bitmap", "PNG", "DeviceIndependentBitmap"] {
                let f = windows::core::HSTRING::from(format);
                let n = (&items)
                    .into_iter()
                    .filter(|i| i.Content().and_then(|v| v.Contains(&f)).unwrap_or(false))
                    .count();
                eprintln!("Windows history metadata: {count} items, {n} {format}");
            }
        })
        .join()
        .unwrap();
    }
    #[test]
    fn check_paste_identity() {
        let c = Focus {
            window: 2,
            control: 3,
            pid: 77,
            sequence: 11,
        };
        assert!(c.matches(c, 11));
        assert!(!c.matches(c, 12));
        assert!(!c.matches(Focus { window: 4, ..c }, 11));
        assert!(!c.matches(Focus { control: 33, ..c }, 11));
        assert!(!c.matches(Focus { pid: 45, ..c }, 11));
        assert!(!Focus::default().matches(Focus::default(), 0));
    }
    #[test]
    fn unicode_file_batch_and_malformed_dib() {
        let paths = vec![
            r"C:\Thử abc.png".to_string(),
            r"D:\Tài liệu\b.pdf".to_string(),
        ];
        assert_eq!(file_list(&make_list(&paths)).unwrap(), paths);
        assert!(file_list(&[0; 20]).is_none());
        assert!(dimensions(&[]).is_none());
        let mut img = vec![0; 44];
        img[0] = 40;
        img[4] = 1;
        img[8] = 1;
        img[12] = 1;
        img[14] = 24;
        assert_eq!(dimensions(&img), Some((1, 1)));
        img[8] = 30;
        assert!(dimensions(&img).is_none());
    }
}
