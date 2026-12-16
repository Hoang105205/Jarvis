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
    let hint = wide(&app(|p| {
        format!(
            "Jarvis 3 · {}  |  {}",
            p.key.map_or("Lookup", |i| SHORTCUTS[i]),
            p.clip_key.map_or("Clipboard", |i| controls::CLIP_KEYS[i])
        )
    }));
    icon.szTip[..hint.len()].copy_from_slice(&hint);
    let ok = Shell_NotifyIconW(op, &icon) != 0;
    app(|p| p.in_tray = ok && op != NIM_DELETE)
}
pub unsafe fn notify(h: HWND, msg: &str) {
    let mut icon = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        uID: 42,
        hWnd: h,
        uFlags: NIF_INFO,
        ..Default::default()
    };
    for (a, b) in icon.szInfo.iter_mut().take(255).zip(msg.encode_utf16()) {
        *a = b
    }
    icon.szInfoTitle[..7].copy_from_slice(&wide("Jarvis"));
    Shell_NotifyIconW(NIM_MODIFY, &icon);
}
pub unsafe fn register(h: HWND, clip: bool, i: usize) -> bool {
    let mods = [
        MOD_ALT,
        MOD_ALT | MOD_CONTROL,
        if clip { MOD_ALT } else { MOD_CONTROL },
    ];
    let key = if clip {
        [VK_C, VK_C, VK_V][i]
    } else {
        VK_SPACE
    };
    RegisterHotKey(
        h,
        if clip { 23 } else { 22 },
        mods[i] | MOD_NOREPEAT,
        key as u32,
    ) != 0
}
pub unsafe fn shortcut(h: HWND) {
    let (wanted, c, exists) = app(|p| {
        (
            p.prefs.key as usize,
            p.prefs.extra["clip_key"].as_u64().unwrap_or(0) as usize,
            p.in_tray,
        )
    });
    let lookup = (0..3)
        .map(|n| (wanted + n) % 3)
        .find(|&i| register(h, false, i));
    let clip = (0..3)
        .map(|n| (c.min(2) + n) % 3)
        .find(|&i| register(h, true, i));
    app(|p| {
        p.key = lookup;
        p.clip_key = clip;
    });
    tray(h, if exists { NIM_MODIFY } else { NIM_ADD });
    if lookup != Some(wanted) || clip != Some(c) {
        notify(
            h,
            &app(|p| {
                format!(
                    "{}  {}  ·  {}",
                    p.tr("Phím bận. Đang dùng", "Shortcut busy. Using"),
                    p.key.map_or("Tray", |i| SHORTCUTS[i]),
                    p.clip_key.map_or("Tray", |i| controls::CLIP_KEYS[i])
                )
            }),
        )
    }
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
    app(|p| {
        add(
            m,
            1,
            &format!("Lookup     {}", p.key.map_or("", |i| SHORTCUTS[i])),
            false,
        );
        add(
            m,
            4,
            &format!(
                "Clipboard     {}",
                p.clip_key.map_or("", |i| controls::CLIP_KEYS[i])
            ),
            false,
        );
        if p.config().mode != 0 {
            add(
                m,
                5,
                p.tr("Tạm dừng lịch sử", "Pause history"),
                p.config().paused,
            );
            add(
                m,
                6,
                p.tr("Bỏ qua lần sao chép tiếp", "Ignore next copy"),
                false,
            );
        }
        add(m, 0, "", false);
        add(m, 2, p.tr("Cài đặt", "Settings"), false);
        add(m, 3, p.tr("Thoát Jarvis", "Quit Jarvis"), false);
    });
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    match popup(h, m, pt) {
        1 => present(h),
        4 => controls::launch(h, true),
        2 => settings(h),
        3 => {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        5 => app(|p| {
            p.prefs.extra["paused"] = (!p.config().paused).into();
            p.prefs.save();
            let cfg = p.config();
            if let Some(c) = &mut p.clips {
                c.configure(cfg)
            }
        }),
        6 => app(|p| {
            if let Some(c) = &mut p.clips {
                c.skip_next()
            }
        }),
        _ => {}
    }
}
pub unsafe fn settings(h: HWND) {
    crate::settings::open(h)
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
