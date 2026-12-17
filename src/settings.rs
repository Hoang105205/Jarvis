//! One settings window for the launcher and the clipboard.
// Controls apply immediately. Storage modes require explicit consent.
use super::*;
use serde_json::json;
use std::cell::Cell;

thread_local! {
    static TAB:Cell<i32>=const{Cell::new(0)};
    static FONT:Cell<HFONT>=const{Cell::new(null_mut())};
    static TITLE:Cell<HFONT>=const{Cell::new(null_mut())};
}
fn tr(vi: &'static str, en: &'static str) -> &'static str {
    app(|p| p.tr(vi, en))
}
fn page_names() -> [&'static str; 8] {
    if app(|p| p.en()) {
        [
            "General",
            "Appearance",
            "Shortcuts",
            "Lookup",
            "Clipboard",
            "Privacy",
            "Advanced",
            "About",
        ]
    } else {
        [
            "Chung",
            "Giao diện",
            "Phím tắt",
            "Tìm kiếm",
            "Clipboard",
            "Riêng tư",
            "Nâng cao",
            "Giới thiệu",
        ]
    }
}
unsafe fn child(h: HWND, id: i32, kind: &str, text: &str, r: [i32; 4], style: u32) -> HWND {
    let [x, y, w, n] = r;
    let c = CreateWindowExW(
        0,
        wide(kind).as_ptr(),
        wide(text).as_ptr(),
        WS_VISIBLE | WS_CHILD | style,
        x,
        y,
        w,
        n,
        h,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(
        c,
        WM_SETFONT,
        if id == 90 { TITLE.get() } else { FONT.get() } as _,
        1,
    );
    c
}
unsafe fn label(h: HWND, y: i32, t: &str) {
    child(
        h,
        0,
        "STATIC",
        t,
        [
            208,
            y,
            450,
            if TAB.get() == 6 || TAB.get() == 2 && y < 400 {
                28
            } else {
                55
            },
        ],
        0,
    );
}
unsafe fn button(h: HWND, id: i32, y: i32, t: &str) {
    child(h, id, "BUTTON", t, [208, y, 450, 34], WS_TABSTOP);
}
unsafe fn entry(h: HWND, id: i32, y: i32, w: i32, t: &str, numeric: bool) {
    let edit = child(
        h,
        id,
        "EDIT",
        t,
        [208, y, w, 28],
        WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32 | if numeric { ES_NUMBER as u32 } else { 0 },
    );
    SendMessageW(edit, 0xc5, if numeric { 5 } else { 512 }, 0);
}
unsafe fn text(h: HWND, id: i32) -> String {
    let mut b = [0u16; 513];
    let len = GetWindowTextW(GetDlgItem(h, id), b.as_mut_ptr(), 513);
    String::from_utf16_lossy(&b[..len as usize])
}
unsafe fn msg(h: HWND, body: &str, flags: u32) -> i32 {
    MessageBoxW(h, wide(body).as_ptr(), wide("Jarvis").as_ptr(), flags)
}
unsafe fn confirm(h: HWND, body: &str) -> bool {
    msg(h, body, MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) == IDYES
}
unsafe fn page(h: HWND) {
    let visible = IsWindowVisible(h) != 0;
    if visible {
        SendMessageW(h, WM_SETREDRAW, 0, 0);
    }
    loop {
        let c = GetWindow(h, GW_CHILD);
        if c.is_null() {
            break;
        }
        DestroyWindow(c);
    }
    let tab = TAB.get();
    let names = page_names();
    SetWindowTextW(h, wide(tr("Cài đặt Jarvis", "Jarvis Settings")).as_ptr());
    child(h, 90, "STATIC", names[tab as usize], [208, 24, 455, 36], 0);
    for (i, name) in names.iter().enumerate() {
        child(
            h,
            10 + i as i32,
            "BUTTON",
            name,
            [18, 24 + 46 * i as i32, 158, 37],
            WS_TABSTOP
                | if i as i32 == tab {
                    BS_DEFPUSHBUTTON as u32
                } else {
                    BS_FLAT as u32
                },
        );
    }
    child(
        h,
        99,
        "BUTTON",
        tr("Xong", "Done"),
        [18, 440, 158, 34],
        WS_TABSTOP,
    );
    let (prefs, c, key, clip) = app(|p| (p.prefs.clone(), p.config(), p.key, p.clip_key));
    let v = &prefs.extra;
    let on = |b| {
        if b {
            tr("Bật", "On")
        } else {
            tr("Tắt", "Off")
        }
    };
    let opt = |id, y, name: &str, b| button(h, id, y, &format!("{name}    ·    {}", on(b)));
    match tab {
        0 => {
            label(
                h,
                77,
                tr(
                    "Chọn ngôn ngữ hiển thị. Cả hai cửa sổ dùng chung lựa chọn này.",
                    "Choose a display language for Lookup and Clipboard.",
                ),
            );
            button(
                h,
                20,
                139,
                if c.english {
                    "English  →  Tiếng Việt"
                } else {
                    "Tiếng Việt  →  English"
                },
            );
            label(
                h,
                216,
                tr(
                    "Jarvis chạy trong khay hệ thống. Chọn biểu tượng để tìm kiếm hoặc bấm chuột phải để mở menu.",
                    "Jarvis stays in the system tray. Click the icon for Lookup or right-click for the menu.",
                ),
            );
            button(h, 21, 307, tr("Mở thư mục dữ liệu", "Open data folder"));
        }
        1 => {
            for (i, t) in [
                tr("Theo Windows", "System"),
                tr("Sáng", "Light"),
                tr("Tối", "Dark"),
            ]
            .iter()
            .enumerate()
            {
                button(
                    h,
                    30 + i as i32,
                    78 + 42 * i as i32,
                    &format!("{} {t}", if prefs.tone == i as u8 { "✓" } else { "" }),
                );
            }
            opt(33, 223, tr("Hiệu ứng kính", "Glass effect"), !prefs.solid);
            opt(
                34,
                270,
                tr(
                    "Clipboard Direct2D (thử nghiệm)",
                    "Direct2D clipboard (experimental)",
                ),
                v["direct"] == true,
            );
            opt(
                35,
                317,
                tr("Xem trước khi rê chuột", "Preview on hover"),
                v["hover"] != false,
            );
            label(
                h,
                369,
                tr(
                    "Nếu hiển thị không rõ, hãy tắt hiệu ứng kính hoặc Direct2D.",
                    "Turn off glass or Direct2D if text becomes hard to read.",
                ),
            );
        }
        2 => {
            label(h, 72, tr("Tìm kiếm", "Lookup"));
            for i in 0..3 {
                button(
                    h,
                    40 + i,
                    105 + i * 40,
                    &format!(
                        "{} {}",
                        if key == Some(i as usize) { "✓" } else { "" },
                        SHORTCUTS[i as usize]
                    ),
                );
                button(
                    h,
                    43 + i,
                    277 + i * 40,
                    &format!(
                        "{} {}",
                        if clip == Some(i as usize) { "✓" } else { "" },
                        controls::CLIP_KEYS[i as usize]
                    ),
                );
            }
            label(h, 229, "Clipboard");
            label(
                h,
                412,
                tr(
                    "Phím đang dùng có dấu ✓. Đổi phím nếu trùng ứng dụng khác.",
                    "A checkmark shows the active key. Choose a different one if another app has claimed it.",
                ),
            );
        }
        3 => {
            opt(
                50,
                78,
                tr("Tìm dấu trang", "Search browser bookmarks"),
                prefs.bookmarks,
            );
            opt(
                51,
                121,
                tr("Học từ các lựa chọn", "Learn from selections"),
                v["learning"] != false,
            );
            opt(
                52,
                164,
                tr("Gợi ý trên trang chính", "Show suggestions on launch"),
                v["suggestions"] != false,
            );
            button(
                h,
                53,
                207,
                tr("Quên lựa chọn đã lưu", "Forget learned choices"),
            );
            label(
                h,
                269,
                tr(
                    "Bỏ qua các ổ đĩa theo ký tự (ví dụ DE). Khởi động lại Jarvis để áp dụng thay đổi ổ đĩa.",
                    "Exclude drive letters, e.g. DE. Restart Jarvis to apply drive changes.",
                ),
            );
            entry(h, 151, 333, 450, &prefs.exclude, false);
            button(
                h,
                54,
                375,
                tr("Lưu danh sách ổ loại trừ", "Save excluded drives"),
            );
        }
        4 => {
            label(
                h,
                72,
                tr(
                    "Chế độ Windows đọc văn bản và ảnh khi bạn mở Clipboard.",
                    "Windows mode reads text and images when you open Clipboard.",
                ),
            );
            for (i, t) in [
                "Windows · Win + V",
                tr("Trong phiên (RAM)", "This session (memory only)"),
                tr("Lưu trên máy (mã hóa)", "Save on this PC (encrypted)"),
            ]
            .iter()
            .enumerate()
            {
                button(
                    h,
                    60 + i as i32,
                    137 + 42 * i as i32,
                    &format!("{} {t}", if c.mode as usize == i { "✓" } else { "" }),
                );
            }
            if c.mode != 0 {
                opt(63, 279, tr("Tạm dừng thu thập", "Pause capture"), c.paused);
                button(
                    h,
                    64,
                    322,
                    tr("Bỏ qua lần sao chép tiếp", "Ignore next copy"),
                );
            }
            label(
                h,
                386,
                tr(
                    "Enter chỉ chép. Alt + Enter dán. Alt + Shift + Enter dán chữ thuần. Ctrl + P ghim. Alt + Delete xóa.",
                    "Enter copies. Alt + Enter pastes. Alt + Shift + Enter pastes plain text. Ctrl + P pins. Alt + Delete removes.",
                ),
            );
        }
        5 => {
            label(
                h,
                74,
                tr(
                    "Bỏ qua ứng dụng (tên .exe, phân cách bằng dấu phẩy). Hãy tạm dừng trước khi chép thông tin nhạy cảm.",
                    "Ignored applications (comma-separated .exe names). Pause capture before copying sensitive data.",
                ),
            );
            entry(h, 152, 137, 450, &c.ignore, false);
            button(h, 70, 180, tr("Lưu danh sách bỏ qua", "Save ignored apps"));
            if c.mode != 0 {
                button(
                    h,
                    71,
                    251,
                    tr("Xóa lịch sử, giữ mục ghim", "Clear history except pins"),
                );
                button(
                    h,
                    72,
                    294,
                    tr("Xóa cả lịch sử và mục ghim", "Clear history including pins"),
                );
            }
            label(
                h,
                366,
                tr(
                    "Chỉ xóa lịch sử Jarvis của chế độ đang chọn. Bản sao trong Windows và Ditto vẫn còn.",
                    "Clearing affects the current Jarvis history only. Windows and Ditto may keep separate copies.",
                ),
            );
        }
        6 => {
            for (i, (t, n)) in [
                (tr("Số mục (10–5000)", "Items (10–5000)"), c.limit),
                (tr("Số ngày (1–365)", "Days (1–365)"), c.days as usize),
                ("MiB (5–512)", c.mib),
            ]
            .iter()
            .enumerate()
            {
                let y = 72 + 76 * i as i32;
                label(h, y, t);
                entry(h, 160 + i as i32, y + 31, 180, &n.to_string(), true);
            }
            button(
                h,
                80,
                314,
                tr("Lưu giới hạn mã hóa", "Save encrypted history limits"),
            );
            label(
                h,
                380,
                tr(
                    "Giảm giới hạn có thể loại mục cũ chưa ghim. Các giới hạn này dùng cho lịch sử lưu trên máy.",
                    "Lower limits may remove older unpinned items. These limits apply to encrypted history.",
                ),
            );
        }
        _ => {
            label(h, 78, "Jarvis 3.0.0   ·   Local preview\r\nHuy Hoang Luu");
            label(
                h,
                169,
                tr(
                    "Bản thử riêng. Cập nhật thủ công từ trang phát hành.",
                    "Local review build. Updates are installed manually.",
                ),
            );
            button(h, 81, 240, tr("Trang dự án", "Project page"));
            button(h, 82, 285, tr("Xem bản phát hành", "View releases"));
        }
    }
    if !visible {
        return;
    }
    SendMessageW(h, WM_SETREDRAW, 1, 0);
    RedrawWindow(
        h,
        null(),
        null_mut(),
        RDW_ERASE | RDW_INVALIDATE | RDW_ALLCHILDREN,
    );
    SetFocus(GetDlgItem(h, 10 + tab));
}

unsafe fn apply(h: HWND, id: i32, owner: HWND) {
    if (10..=17).contains(&id) {
        TAB.set(id - 10);
        page(h);
        return;
    }
    let mut pref = app(|p| p.prefs.clone());
    let v = &mut pref.extra;
    match id {
        20 => v["en"] = json!(!app(|p| p.en())),
        21 => {
            let dir = jarvis::folder();
            if std::fs::create_dir_all(&dir).is_ok() {
                desktop::open(h, &dir.to_string_lossy());
            }
            return;
        }
        30..=32 => pref.tone = (id - 30) as u8,
        33 => pref.solid = !pref.solid,
        35 => v["hover"] = json!(v["hover"] == false),
        34 => v["direct"] = json!(v["direct"] != true),
        40..=45 => {
            let clip = id >= 43;
            let n = ((id - 40) % 3) as usize;
            let old = app(|p| if clip { p.clip_key } else { p.key });
            if old == Some(n) {
                return;
            }
            let code = if clip { 23 } else { 22 };
            UnregisterHotKey(owner, code);
            if !desktop::register(owner, clip, n) {
                if let Some(i) = old
                    && !desktop::register(owner, clip, i)
                {
                    app(|p| {
                        if clip {
                            p.clip_key = None
                        } else {
                            p.key = None
                        }
                    })
                }
                msg(
                    h,
                    &format!(
                        "{} · {}",
                        if clip {
                            controls::CLIP_KEYS[n]
                        } else {
                            SHORTCUTS[n]
                        },
                        tr("Phím đang được dùng", "Shortcut unavailable")
                    ),
                    MB_ICONWARNING,
                );
                return;
            }
            app(|p| {
                if clip {
                    p.clip_key = Some(n)
                } else {
                    p.key = Some(n)
                }
            });
            if clip {
                v["clip_key"] = json!(n)
            } else {
                pref.key = n as u8
            }
        }
        50 => pref.bookmarks = !pref.bookmarks,
        51 => v["learning"] = json!(v["learning"] == false),
        52 => v["suggestions"] = json!(v["suggestions"] == false),
        53 => {
            if !confirm(
                h,
                tr("Quên các lựa chọn đã lưu?", "Forget learned choices?"),
            ) {
                return;
            }
            pref.forget()
        }
        54 => {
            pref.exclude = text(h, 151)
                .chars()
                .filter(char::is_ascii_alphabetic)
                .collect::<String>()
                .to_ascii_uppercase()
        }
        60..=62 => {
            let mode = (id - 60) as u8;
            if mode == app(|p| p.config().mode) {
                return;
            }
            let question = match mode {
                1 => tr(
                    "Cho phép Jarvis lưu các lần sao chép mới trong RAM đến khi thoát? Nội dung có thể gồm dữ liệu riêng tư.",
                    "Allow Jarvis to keep new copies in memory until exit? Copies may contain private data.",
                ),
                2 => tr(
                    "Cho phép lưu các bản sao mới trên máy, mã hóa theo tài khoản Windows này? Dữ liệu nhạy cảm có thể được lưu. Đổi máy hoặc tài khoản có thể không đọc được dữ liệu.",
                    "Save new copies on this computer, encrypted for this Windows account? Sensitive items may be included. Another PC or account may not be able to read them.",
                ),
                _ => tr(
                    "Dừng thu thập riêng? Dữ liệu phiên sẽ mất. Kho đã mã hóa vẫn còn.",
                    "Stop capture? Session items will be lost. Encrypted history will remain.",
                ),
            };
            if !confirm(h, question) {
                return;
            }
            v["mode"] = json!(mode);
            v["paused"] = json!(false);
        }
        63 => v["paused"] = json!(v["paused"] != true),
        64 => {
            app(|p| {
                if let Some(c) = &mut p.clips {
                    c.skip_next()
                }
            });
            return;
        }
        70 => v["ignore"] = json!(text(h, 152)),
        71 | 72 => {
            if confirm(
                h,
                if id == 72 {
                    tr(
                        "Xóa cả mục ghim? Không thể hoàn tác.",
                        "Delete everything including pinned items? This cannot be undone.",
                    )
                } else {
                    tr("Xóa lịch sử chưa ghim?", "Clear unpinned items?")
                },
            ) {
                app(|p| {
                    if let Some(c) = &p.clips {
                        c.clear(id == 72)
                    }
                });
            }
            return;
        }
        80 => {
            for (i, (key, min, max)) in [("limit", 10, 5000), ("days", 1, 365), ("mib", 5, 512)]
                .iter()
                .enumerate()
            {
                let n = text(h, 160 + i as i32).parse::<i32>().unwrap_or(0);
                if n < *min || n > *max {
                    msg(
                        h,
                        tr("Giá trị ngoài giới hạn", "Value outside the allowed range"),
                        MB_ICONWARNING,
                    );
                    return;
                }
                v[key] = json!(n);
            }
            if !confirm(
                h,
                tr(
                    "Áp dụng giới hạn và dọn các mục cũ?",
                    "Apply limits and prune older items?",
                ),
            ) {
                return;
            }
        }
        81 | 82 => {
            desktop::open(
                h,
                if id == 81 {
                    "https://github.com/Hoang105205/Jarvis"
                } else {
                    "https://github.com/Hoang105205/Jarvis/releases/latest"
                },
            );
            return;
        }
        99 => {
            DestroyWindow(h);
            return;
        }
        _ => return,
    }
    if !pref.save() {
        msg(
            h,
            tr("Không lưu được cài đặt", "Could not save settings"),
            MB_ICONWARNING,
        );
        if !(40..=45).contains(&id) {
            return;
        }
    }
    app(|p| {
        p.prefs = pref;
        if matches!(id, 20 | 60..=63 | 70 | 80) {
            let cfg = p.config();
            if let Some(c) = &mut p.clips {
                c.configure(cfg)
            }
        }
    });
    desktop::tray(owner, NIM_MODIFY);
    desktop::theme(owner);
    page(h)
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_COMMAND && w >> 16 == 0 {
        let id = (w & 65535) as i32;
        if id == 2 {
            DestroyWindow(h);
        } else {
            apply(h, id, GetWindow(h, GW_OWNER));
        }
        return 0;
    }
    if m == WM_CTLCOLORSTATIC {
        let dc = w as HDC;
        SetTextColor(dc, 0x492916);
        SetBkColor(dc, 0xffffff);
        return GetStockObject(WHITE_BRUSH) as isize;
    }
    DefWindowProcW(h, m, w, l)
}
pub unsafe fn open(owner: HWND) {
    if app(|p| p.modal) {
        return;
    }
    controls::hide_preview(owner);
    app(|p| p.modal = true);
    let shown = IsWindowVisible(owner) != 0;
    if shown {
        ShowWindow(owner, SW_HIDE);
    }
    let class = wide("Jarvis.Settings.v3");
    let module = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: module,
        lpszClassName: class.as_ptr(),
        hbrBackground: GetStockObject(WHITE_BRUSH),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(module, 101usize as _),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let mut r = RECT {
        right: 690,
        bottom: 500,
        ..Default::default()
    };
    let style = WS_CAPTION | WS_SYSMENU | WS_POPUP;
    AdjustWindowRect(&mut r, style, 0);
    let w = r.right - r.left;
    let ht = r.bottom - r.top;
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info);
    let area = info.rcWork;
    let h = CreateWindowExW(
        WS_EX_CONTROLPARENT,
        class.as_ptr(),
        wide("Jarvis").as_ptr(),
        style,
        (area.left + area.right - w) / 2,
        (area.top + area.bottom - ht) / 2,
        w,
        ht,
        owner,
        null_mut(),
        module,
        null(),
    );
    if !h.is_null() {
        FONT.set(view::face(16, 400, false));
        TITLE.set(view::face(25, 600, false));
        TAB.set(if app(|p| p.clip()) { 4 } else { 0 });
        page(h);
        EnableWindow(owner, 0);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        SetFocus(GetDlgItem(h, 10 + TAB.get()));
        let mut m = MSG::default();
        while IsWindow(h) != 0 {
            let got = GetMessageW(&mut m, null_mut(), 0, 0);
            if got <= 0 {
                if got == 0 {
                    PostQuitMessage(m.wParam as i32)
                }
                break;
            }
            if m.message == WM_KEYDOWN && m.wParam == VK_ESCAPE as usize {
                DestroyWindow(h);
                break;
            }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        EnableWindow(owner, 1);
        DeleteObject(FONT.replace(null_mut()));
        DeleteObject(TITLE.replace(null_mut()));
    }
    app(|p| p.modal = false);
    if shown && IsWindow(owner) != 0 {
        controls::sync_header(owner);
        app(|p| p.query(true));
        ShowWindow(owner, SW_SHOW);
        SetForegroundWindow(owner);
        SetFocus(input(owner));
        redraw(owner);
    }
}
#[test]
fn hidden_settings_pages_in_both_languages() {
    unsafe {
        let h = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            690,
            500,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        for en in [false, true] {
            app(|p| p.prefs.extra = json!({"en":en}));
            for tab in 0..8 {
                TAB.set(tab);
                page(h);
                assert_eq!(IsWindowVisible(h), 0);
                assert!(GetWindowTextLengthW(GetDlgItem(h, 90)) > 0);
                for id in 10..18 {
                    assert!(GetWindowTextLengthW(GetDlgItem(h, id)) > 0);
                }
            }
        }
        DestroyWindow(h);
    }
}
