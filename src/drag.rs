use super::*;
use std::{collections::HashSet, sync::Mutex, time::Duration};
use windows::{
    Win32::{
        Foundation::{E_OUTOFMEMORY, HGLOBAL, HWND as Window},
        System::{
            Com::{
                DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
            },
            Ole::{
                CF_HDROP, CF_UNICODETEXT, DROPEFFECT_COPY, OleFlushClipboard, OleInitialize,
                OleSetClipboard, OleUninitialize, ReleaseStgMedium,
            },
        },
        UI::Shell::SHCreateDataObject,
    },
    core::Result,
};
use windows_sys::Win32::System::{DataExchange::RegisterClipboardFormatW, Memory::*};

pub struct Ole;
impl Ole {
    pub fn start() -> Result<Self> {
        unsafe { OleInitialize(None)? }
        Ok(Self)
    }
}
impl Drop for Ole {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

pub fn candidate(row: &Row) -> bool {
    row.file_path().is_some()
}

fn format(cf: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: cf,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as _,
        ..Default::default()
    }
}
unsafe fn attach(data: &IDataObject, cf: u16, words: &[u16]) -> Result<()> {
    let mem = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(words));
    if mem.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    let mut medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as _,
        u: STGMEDIUM_0 {
            hGlobal: HGLOBAL(mem),
        },
        ..Default::default()
    };
    let dst = GlobalLock(mem);
    if dst.is_null() {
        ReleaseStgMedium(&mut medium);
        return Err(E_OUTOFMEMORY.into());
    }
    std::ptr::copy_nonoverlapping(words.as_ptr(), dst.cast::<u16>(), words.len());
    GlobalUnlock(mem);
    let result = data.SetData(&format(cf), &medium, true);
    if result.is_err() {
        ReleaseStgMedium(&mut medium)
    }
    result
}
pub enum Payload {
    Lookup(Vec<Row>),
    History(Vec<String>),
}
struct FileBatch {
    rows: Vec<Row>,
    paths: Vec<String>,
}
impl FileBatch {
    fn validate(payload: Payload) -> (Self, Vec<String>) {
        let mut valid = Vec::new();
        let mut paths = Vec::new();
        let mut missing = Vec::new();
        let mut seen = HashSet::new();
        let rows = match payload {
            Payload::Lookup(rows) => rows,
            Payload::History(files) => {
                for file in files {
                    let path = file.replace('/', "\\");
                    if !seen.insert(path.clone()) {
                        continue;
                    }
                    let p = std::path::Path::new(&path);
                    if !path.starts_with("\\\\") && p.is_absolute() && p.exists() {
                        paths.push(path)
                    } else {
                        missing.push(
                            p.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                        )
                    }
                }
                // History never contributes paths or queries to Lookup learning.
                return (
                    Self {
                        rows: vec![],
                        paths,
                    },
                    missing,
                );
            }
        };
        for r in rows {
            let Some(path) = r.file_path() else { continue };
            let path = path.replace('/', "\\");
            if !seen.insert(path.clone()) {
                continue;
            }
            if std::path::Path::new(&path)
                .metadata()
                .is_ok_and(|m| m.is_dir() == (r.symbol == 2))
            {
                valid.push(r);
                paths.push(path)
            } else {
                missing.push(r.title)
            }
        }
        (Self { rows: valid, paths }, missing)
    }
    unsafe fn object(&self, text: bool) -> Result<IDataObject> {
        // Desktop data object with explicit DROPFILES. The file list can span volumes.
        let data: IDataObject = SHCreateDataObject(None, None, None)?;
        if text {
            attach(&data, CF_UNICODETEXT.0, &wide(&self.paths.join("\r\n")))?;
        } else {
            // DROPFILES is five 32-bit fields. pFiles=20 and fWide=TRUE.
            let mut words = vec![20, 0, 0, 0, 0, 0, 0, 0, 1, 0];
            for path in &self.paths {
                words.extend(path.encode_utf16());
                words.push(0)
            }
            words.push(0);
            attach(&data, CF_HDROP.0, &words)?;
            let effect = RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr());
            if effect != 0 {
                attach(&data, effect as _, &[1, 0])?
            }
        }
        let mark = RegisterClipboardFormatW(wide("Jarvis.InternalCopy.v3").as_ptr());
        if mark != 0 {
            attach(&data, mark as _, &[1, 0])?
        }
        Ok(data)
    }
    unsafe fn publish(&self, text: bool) -> Result<()> {
        let _ole = Ole::start()?;
        let data = self.object(text)?;
        for retry in 0..4 {
            match OleSetClipboard(&data) {
                Ok(()) => return OleFlushClipboard(),
                Err(e) if retry == 3 => return Err(e),
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        unreachable!()
    }
}
unsafe fn prepare(h: HWND, rows: Payload, dragging: bool) -> Option<FileBatch> {
    let (batch, missing) = FileBatch::validate(rows);
    let en = app(|p| p.en());
    if !missing.is_empty() {
        let msg = if en {
            format!("{} unavailable · {}", missing.len(), missing[0])
        } else {
            format!("{} mục không khả dụng · {}", missing.len(), missing[0])
        };
        if batch.paths.is_empty() {
            app(|p| p.notice = msg);
            redraw(h);
            return None;
        }
        // Once a modal dialog has consumed the mouse release, never resume a drag.
        app(|p| p.modal = true);
        let prompt = if dragging && en {
            "Drag cancelled. Copy the available files to the clipboard instead?"
        } else if dragging {
            "Đã hủy kéo. Sao chép các tệp còn lại vào clipboard?"
        } else if en {
            "Continue with available items?"
        } else {
            "Tiếp tục với các mục còn lại?"
        };
        let agreed = MessageBoxW(
            h,
            wide(&format!("{msg}\n{prompt}")).as_ptr(),
            wide("Jarvis").as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES;
        app(|p| p.modal = false);
        if !agreed {
            return None;
        }
        if dragging {
            queue_copy(h, batch, false);
            return None;
        }
    }
    (!batch.paths.is_empty()).then_some(batch)
}
fn learn(rows: &[Row], query: &str) {
    if rows.is_empty() {
        return;
    }
    app(|p| {
        for row in rows {
            p.prefs.record(query, row, 1)
        }
        p.prefs.save();
    })
}
pub const COPIED: u32 = WM_APP + 66;
struct Outcome {
    rows: Vec<Row>,
    query: String,
    ticket: usize,
    success: bool,
}
static RESULT: Mutex<Option<Outcome>> = Mutex::new(None);
static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub unsafe fn copy(h: HWND, rows: Vec<Row>, paths_only: bool) {
    let Some(batch) = prepare(h, Payload::Lookup(rows), false) else {
        return;
    };
    queue_copy(h, batch, paths_only);
}
unsafe fn queue_copy(h: HWND, batch: FileBatch, paths_only: bool) {
    if BUSY.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    let (query, ticket) = app(|p| (p.text.clone(), p.query_id));
    let id = h as usize;
    std::thread::spawn(move || {
        let success = batch.publish(paths_only).is_ok();
        *RESULT.lock().unwrap() = Some(Outcome {
            rows: batch.rows,
            query,
            ticket,
            success,
        });
        PostMessageW(id as _, COPIED, 0, 0);
    });
}
pub unsafe fn finish_copy(h: HWND) {
    let Some(done) = RESULT.lock().unwrap().take() else {
        return;
    };
    BUSY.store(false, std::sync::atomic::Ordering::Release);
    if done.success {
        learn(&done.rows, &done.query)
    }
    if app(|p| {
        p.query_id != done.ticket || p.text != done.query || p.clip() != done.rows.is_empty()
    }) {
        return;
    }
    if done.success {
        dismiss(h)
    } else {
        app(|p| {
            p.notice = if p.en() {
                "Clipboard busy. Try again."
            } else {
                "Không thể sao chép. Thử lại."
            }
            .into()
        });
        redraw(h)
    }
}
pub unsafe fn start(h: HWND, rows: Payload) {
    let Some(batch) = prepare(h, rows, true) else {
        return;
    };
    if GetAsyncKeyState(VK_LBUTTON as i32) >= 0 {
        return;
    }
    let query = app(|p| {
        p.modal = true;
        p.over = None;
        p.text.clone()
    });
    let result = batch.object(false).and_then(|data| {
        ShowWindow(h, SW_HIDE);
        windows::Win32::UI::Shell::SHDoDragDrop(Some(Window(h)), &data, None, DROPEFFECT_COPY)
    });
    if IsWindow(h) == 0 {
        return;
    }
    app(|p| {
        p.modal = false;
        p.notice.clear()
    });
    match result {
        Ok(effect) if effect == DROPEFFECT_COPY => {
            learn(&batch.rows, &query);
            dismiss(h)
        }
        other => {
            if other.is_err() {
                app(|p| {
                    p.notice = if p.en() {
                        "Can't drag. Check the files."
                    } else {
                        "Không thể kéo. Hãy kiểm tra lại tệp."
                    }
                    .into()
                })
            }
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            SetFocus(input(h));
            redraw(h)
        }
    }
}
#[test]
fn drop_payload_round_trip() {
    let _ole = Ole::start().unwrap();
    let paths = vec![r"D:\thử kéo\a.txt".into(), r"E:\x\a.txt".into()];
    let batch = FileBatch {
        paths,
        rows: vec![],
    };
    unsafe {
        for _ in 0..50 {
            let obj = batch.object(false).unwrap();
            let mut medium = obj.GetData(&format(CF_HDROP.0)).unwrap();
            let handle = medium.u.hGlobal.0;
            let ptr = GlobalLock(handle);
            assert!(!ptr.is_null());
            let expected = wide(&format!("{}\0", batch.paths.join("\0")));
            assert_eq!(
                std::slice::from_raw_parts(ptr.cast::<u16>().add(10), expected.len()),
                expected
            );
            GlobalUnlock(handle);
            ReleaseStgMedium(&mut medium);
            drop(batch.object(false).unwrap());
        }
        batch
            .object(true)
            .unwrap()
            .QueryGetData(&format(CF_UNICODETEXT.0))
            .ok()
            .unwrap();
    }
}
#[test]
fn history_files_are_local_unique_and_excluded_from_ranking() {
    let path = std::env::current_exe().unwrap();
    let file = path.to_str().unwrap().to_owned();
    let (batch, missing) = FileBatch::validate(Payload::History(vec![
        file.clone(),
        file.clone(),
        r"\\example.invalid\share\x.txt".into(),
        "relative".into(),
    ]));
    assert_eq!(batch.paths, vec![file]);
    assert!(batch.rows.is_empty());
    assert_eq!(missing, vec!["x.txt", "relative"]);
}
