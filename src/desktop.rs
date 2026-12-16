use super::*;
use windows_sys::Win32::{
    Graphics::Dwm::*,
    System::{DataExchange::*, Memory::*, Registry::*},
    UI::Controls::MARGINS,
};
fn pref(key: &str) -> bool {
    let mut bit = 1u32;
    let mut len = 4;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide(key).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut bit as *mut u32).cast(),
            &mut len,
        );
    }
    bit != 0
}
unsafe fn effect(h: HWND, on: bool, night: bool) -> bool {
    let attr = |key: i32, val: i32| {
        DwmSetWindowAttribute(h, key as _, (&val as *const i32).cast(), 4) >= 0
    };
    attr(DWMWA_USE_IMMERSIVE_DARK_MODE, night as i32);
    if attr(
        DWMWA_SYSTEMBACKDROP_TYPE,
        if on {
            DWMSBT_TRANSIENTWINDOW
        } else {
            DWMSBT_NONE
        },
    ) {
        let n = if on { -1 } else { 0 };
        return DwmExtendFrameIntoClientArea(
            h,
            &MARGINS {
                cxLeftWidth: n,
                cxRightWidth: n,
                cyTopHeight: n,
                cyBottomHeight: n,
            },
        ) >= 0
            && on;
    }
    #[repr(C)]
    struct Request {
        key: u32,
        params: *const i32,
        size: usize,
    }
    let module = GetModuleHandleW(wide("user32.dll").as_ptr());
    let Some(f) = windows_sys::Win32::System::LibraryLoader::GetProcAddress(
        module,
        c"SetWindowCompositionAttribute".as_ptr().cast(),
    ) else {
        return false;
    };
    let apply: unsafe extern "system" fn(HWND, *const Request) -> i32 = std::mem::transmute(f);
    let cfg = [if on { 3 } else { 0 }, 0, 0, 0];
    apply(
        h,
        &Request {
            key: 19,
            params: cfg.as_ptr(),
            size: 16,
        },
    ) != 0
        && on
}
pub unsafe fn theme(h: HWND) {
    let (tone, solid) = app(|p| (p.prefs.tone, p.prefs.solid));
    let night = tone == 2 || tone == 0 && !pref("AppsUseLightTheme");
    let opaque_input = GetWindowLongPtrW(input(h), GWL_EXSTYLE) & WS_EX_LAYERED as isize != 0;
    let glass = effect(
        h,
        opaque_input && !solid && pref("EnableTransparency"),
        night,
    );
    app(|p| {
        p.glass = glass;
        p.night = night
    });
    if !input(h).is_null() {
        InvalidateRect(input(h), null(), 1);
    }
}
pub unsafe fn tray(h: HWND, op: u32) {
    let mut icon = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        uID: 42,
        hWnd: h,
        uCallbackMessage: TRAY,
        uFlags: NIF_TIP | NIF_MESSAGE | NIF_ICON,
        hIcon: LoadIconW(GetModuleHandleW(null()), 101usize as _),
        ..Default::default()
    };
    let hint = wide(&format!(
        "Jarvis · {}",
        app(|p| p.key.map_or("Mở", |i| SHORTCUTS[i]))
    ));
    icon.szTip[..hint.len()].copy_from_slice(&hint);
    let ok = Shell_NotifyIconW(op, &icon) != 0;
    app(|p| p.in_tray = ok && op != NIM_DELETE)
}
pub unsafe fn shortcut(h: HWND) {
    let (wanted, exists) = app(|p| (p.prefs.key as usize, p.in_tray));
    UnregisterHotKey(h, 22);
    let mods = [MOD_ALT, MOD_ALT | MOD_CONTROL, MOD_CONTROL];
    let chosen = (0..3)
        .map(|n| (wanted + n) % 3)
        .find(|&i| RegisterHotKey(h, 22, mods[i] | MOD_NOREPEAT, VK_SPACE as u32) != 0);
    app(|p| p.key = chosen);
    tray(h, if exists { NIM_MODIFY } else { NIM_ADD });
}
unsafe fn add(m: HMENU, id: usize, t: &str, checked: bool) {
    AppendMenuW(
        m,
        if id == 0 {
            MF_SEPARATOR
        } else if checked {
            MF_CHECKED
        } else {
            MF_STRING
        },
        id,
        wide(t).as_ptr(),
    );
}
unsafe fn popup(h: HWND, m: HMENU, pt: POINT) -> i32 {
    app(|p| p.modal = true);
    SetForegroundWindow(h);
    let result = TrackPopupMenu(
        m,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTALIGN,
        pt.x,
        pt.y,
        0,
        h,
        null(),
    );
    DestroyMenu(m);
    PostMessageW(h, WM_NULL, 0, 0);
    app(|p| p.modal = false);
    result
}
pub unsafe fn tray_menu(h: HWND) {
    let m = CreatePopupMenu();
    add(m, 1, "Mở Jarvis", false);
    add(m, 2, "Cài đặt", false);
    add(m, 0, "", false);
    add(m, 3, "Thoát Jarvis", false);
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    match popup(h, m, pt) {
        1 => present(h),
        2 => {
            present(h);
            settings(h)
        }
        3 => {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        _ => {}
    }
}
pub unsafe fn settings(h: HWND) {
    let m = CreatePopupMenu();
    let (tone, solid, marks, key, excluded) = app(|p| {
        (
            p.prefs.tone as usize,
            p.prefs.solid,
            p.prefs.bookmarks,
            p.key,
            p.prefs.exclude.clone(),
        )
    });
    for (i, name) in ["Theo Windows", "Sáng", "Tối"].iter().enumerate() {
        add(m, i + 1, name, i == tone)
    }
    add(m, 4, "Hiệu ứng kính", !solid);
    add(m, 0, "", false);
    for (i, name) in SHORTCUTS.iter().enumerate() {
        add(m, i + 10, name, key == Some(i))
    }
    add(m, 0, "", false);
    add(m, 20, "Tìm dấu trang trình duyệt", marks);
    add(m, 21, "Quên lựa chọn đã lưu", false);
    let disks = jarvis::disk::drives();
    for (i, root) in disks.iter().enumerate() {
        let letter = root.to_string_lossy().chars().next().unwrap();
        add(
            m,
            50 + i,
            &format!("Tìm trên ổ {letter}:"),
            !excluded.contains(letter),
        );
    }
    add(m, 0, "", false);
    add(m, 22, "Xem bản phát hành", false);
    add(m, 23, "Jarvis  ·  Huy Hoang Luu", false);
    add(m, 24, "Thoát", false);
    let mut pt = POINT {
        x: WIDTH - 25,
        y: 72,
    };
    ClientToScreen(h, &mut pt);
    let id = popup(h, m, pt);
    match id {
        1..=4 => {
            app(|p| {
                if id == 4 {
                    p.prefs.solid = !solid
                } else {
                    p.prefs.tone = (id - 1) as u8
                }
            });
            theme(h)
        }
        10..=12 => {
            app(|p| p.prefs.key = (id - 10) as u8);
            shortcut(h)
        }
        20 => app(|p| {
            p.prefs.bookmarks = !marks;
            p.query(true)
        }),
        21 => app(|p| {
            p.prefs.learned.clear();
            p.notice = "Đã xóa lựa chọn".into()
        }),
        22 => {
            open(h, "https://github.com/Hoang105205/Jarvis/releases/latest");
            return;
        }
        23 => {
            open(h, "https://github.com/Hoang105205/Jarvis");
            return;
        }
        24 => {
            PostMessageW(h, WM_CLOSE, 0, 0);
            return;
        }
        50..=75 => {
            if let Some(root) = disks.get((id - 50) as usize) {
                let ch = root.to_string_lossy().chars().next().unwrap();
                app(|p| {
                    if excluded.contains(ch) {
                        p.prefs.exclude.retain(|x| x != ch)
                    } else {
                        p.prefs.exclude.push(ch)
                    }
                    p.notice = "Khởi động lại Jarvis để đổi ổ tìm kiếm".into();
                });
            }
        }
        _ => return,
    }
    if !app(|p| p.prefs.save()) {
        app(|p| p.notice = "Không lưu được cài đặt".into())
    }
    SetFocus(input(h));
    redraw(h)
}
pub unsafe fn copy(h: HWND, text: &str) -> bool {
    if OpenClipboard(h) == 0 {
        return false;
    }
    let data = wide(text);
    let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
    let mut ok = false;
    if !mem.is_null() {
        let dst = GlobalLock(mem);
        if !dst.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), dst.cast(), data.len());
            GlobalUnlock(mem);
            ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
        }
        if !ok {
            GlobalFree(mem);
        }
    }
    CloseClipboard();
    ok
}
pub fn reveal(path: &str) -> bool {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return false;
    };
    std::process::Command::new(std::path::PathBuf::from(root).join("explorer.exe"))
        .arg("/select,")
        .arg(path)
        .spawn()
        .is_ok()
}
pub unsafe fn open(h: HWND, path: &str) -> bool {
    ShellExecuteW(
        h,
        wide("open").as_ptr(),
        wide(path).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    ) as isize
        > 32
}
pub unsafe fn action(h: HWND, cmd: &str) -> bool {
    match cmd {
        "lock" => windows_sys::Win32::System::Shutdown::LockWorkStation() != 0,
        "empty" => {
            app(|p| p.modal = true);
            let result = SHEmptyRecycleBinW(h, null(), 0);
            app(|p| p.modal = false);
            result == 0
        }
        "restart" | "sleep" | "off" | "logout" => {
            use windows::Win32::{
                System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
                UI::Shell::{IShellDispatch, Shell},
            };
            let Ok(dialog): windows::core::Result<IShellDispatch> =
                CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER)
            else {
                return false;
            };
            app(|p| p.modal = true);
            let ok = dialog.ShutdownWindows().is_ok();
            app(|p| p.modal = false);
            ok
        }
        "recycle" => open(h, "shell:RecycleBinFolder"),
        "terminal" => open(h, "wt.exe"),
        "control" | "taskmgr" => {
            let Some(root) = std::env::var_os("SystemRoot") else {
                return false;
            };
            let program = if cmd == "control" {
                "control.exe"
            } else {
                "taskmgr.exe"
            };
            std::process::Command::new(
                std::path::PathBuf::from(root)
                    .join("System32")
                    .join(program),
            )
            .spawn()
            .is_ok()
        }
        _ => false,
    }
}
