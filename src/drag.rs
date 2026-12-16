use super::*;
use windows::{
    Win32::{
        Foundation::HWND as Window,
        System::{
            Com::IDataObject,
            Ole::{DROPEFFECT_COPY, OleInitialize, OleUninitialize},
        },
        UI::Shell::{
            BHID_DataObject, BHID_LinkTargetItem, IShellItem, SHCreateItemFromParsingName,
            SHDoDragDrop,
        },
    },
    core::{HSTRING, Result},
};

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
    matches!(&row.target,Target::Open(path) if matches!(row.symbol,1|2) && std::path::Path::new(path).is_absolute())
}

fn file_data(row: &Row) -> Result<IDataObject> {
    let Target::Open(path) = &row.target else {
        return Err(windows::Win32::Foundation::E_INVALIDARG.into());
    };
    let path = path.replace('/', "\\");
    unsafe {
        let mut item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(&path), None)?;
        // Windows Recent contains shortcuts. Drag the original document.
        if row.detail == "Gần đây" && path.to_ascii_lowercase().ends_with(".lnk") {
            item = item.BindToHandler(None, &BHID_LinkTargetItem)?;
        }
        item.BindToHandler(None, &BHID_DataObject)
    }
}

pub unsafe fn start(h: HWND, row: Row) {
    // Do not hold a Panel borrow across OLE's nested Windows message loop.
    app(|p| {
        p.modal = true;
        p.over = None;
    });
    let result = file_data(&row).and_then(|data| {
        ShowWindow(h, SW_HIDE);
        SHDoDragDrop(Some(Window(h)), &data, None, DROPEFFECT_COPY)
    });
    if IsWindow(h) == 0 {
        return;
    }
    app(|p| {
        p.modal = false;
        p.notice.clear()
    });
    match result {
        Ok(effect) if effect == DROPEFFECT_COPY => dismiss(h),
        other => {
            if other.is_err() {
                app(|p| p.notice = "Không thể kéo. Hãy kiểm tra lại tệp.".into());
            }
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            SetFocus(input(h));
            redraw(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};

    #[test]
    fn shell_provides_file_drop_for_unicode_paths() {
        let _ole = Ole::start().unwrap();
        let path = std::env::temp_dir().join(format!("Jarvis thử kéo {}.txt", std::process::id()));
        std::fs::write(&path, b"jarvis").unwrap();
        let row = Row::link("sample", "", 1, &path.to_string_lossy());
        let data = file_data(&row).unwrap();
        let format = FORMATETC {
            cfFormat: windows::Win32::System::Ole::CF_HDROP.0,
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };
        unsafe {
            data.QueryGetData(&format).ok().unwrap();
        }
        drop(data);
        std::fs::remove_file(path).unwrap();
    }
}
