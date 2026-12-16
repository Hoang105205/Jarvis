#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod desktop;
mod session;
mod view;
use jarvis::{Row, Target, simplify, wide};
use session::{PROGRESS, Prefs, RESULTS, Search, home};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
const CLASS: &str = "Jarvis.HuyHoangLuu.Search";
const TRAY: u32 = WM_APP + 51;
const SUMMON: u32 = WM_APP + 52;
const EDIT: i32 = 100;
const WIDTH: i32 = 694;
const MAX_H: i32 = 504;
const SHORTCUTS: [&str; 3] = ["Alt + Space", "Ctrl + Alt + Space", "Ctrl + Space"];
struct Panel {
    prefs: Prefs,
    engine: Option<Search>,
    text: String,
    category: usize,
    items: Vec<Row>,
    active: usize,
    over: Option<usize>,
    key: Option<usize>,
    in_tray: bool,
    glass: bool,
    night: bool,
    query_id: usize,
    waiting: bool,
    notice: String,
    last_h: i32,
    taskbar: u32,
    last_check: Instant,
    modal: bool,
    ready: bool,
    total: usize,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            prefs: Prefs::default(),
            engine: None,
            text: String::new(),
            category: 0,
            items: home(),
            active: 0,
            over: None,
            key: None,
            in_tray: false,
            glass: false,
            night: false,
            query_id: 0,
            waiting: false,
            notice: String::new(),
            last_h: 0,
            taskbar: 0,
            last_check: Instant::now(),
            modal: false,
            ready: false,
            total: 0,
        }
    }
}
impl Panel {
    fn is_home(&self) -> bool {
        self.category == 0 && self.text.trim().is_empty()
    }
    fn first(&self) -> usize {
        self.active.saturating_sub(4)
    }
    fn height(&self) -> i32 {
        if self.is_home() {
            424
        } else {
            198 + 59 * self.items.len().clamp(1, 5) as i32
        }
    }
    fn select(&mut self, offset: isize) {
        if self.items.is_empty() {
            return;
        }
        self.active =
            (self.active as isize + offset).rem_euclid(self.items.len() as isize) as usize;
        self.over = None;
    }
    fn query(&mut self, reload: bool) {
        self.notice.clear();
        self.over = None;
        self.active = 0;
        self.waiting = !self.is_home();
        self.items = if self.is_home() { home() } else { vec![] };
        if let Some(engine) = &self.engine {
            self.query_id = engine.run(self.category, self.text.clone(), &self.prefs, reload)
        }
    }
    fn status(&self) -> String {
        if !self.notice.is_empty() {
            return self.notice.clone();
        }
        if self.waiting {
            return "Đang tìm…".into();
        }
        if !self.ready {
            return format!("Đang lập chỉ mục  ·  {} mục", self.total);
        }
        if self.is_home() {
            return self
                .key
                .map_or("Bấm biểu tượng khay để mở".to_string(), |k| {
                    format!("Jarvis    /    {}", SHORTCUTS[k])
                });
        }
        format!(
            "{} kết quả    ·    Ctrl + 0 về trang chính",
            self.items.len()
        )
    }
}
thread_local! {static UI:RefCell<Panel>=RefCell::new(Panel::default());}
fn app<T>(f: impl FnOnce(&mut Panel) -> T) -> T {
    UI.with(|v| f(&mut v.borrow_mut()))
}

unsafe fn redraw(h: HWND) {
    let resize = app(|p| {
        let n = p.height();
        if n == p.last_h {
            None
        } else {
            p.last_h = n;
            Some(n)
        }
    });
    if let Some(n) = resize {
        let region = CreateRoundRectRgn(0, 0, WIDTH + 1, 87, 86, 86);
        let body = CreateRoundRectRgn(0, 98, WIDTH + 1, n + 1, 56, 56);
        CombineRgn(region, region, body, RGN_OR);
        DeleteObject(body);
        if SetWindowRgn(h, region, 1) == 0 {
            DeleteObject(region);
        }
    }
    InvalidateRect(h, null(), 0);
}
unsafe fn input(h: HWND) -> HWND {
    GetDlgItem(h, EDIT)
}
unsafe fn switch(h: HWND, category: usize, clear: bool) {
    app(|p| {
        p.category = category;
        if clear {
            p.text.clear()
        }
        p.query(false)
    });
    if clear {
        SetWindowTextW(input(h), wide("").as_ptr());
    }
    if IsWindowVisible(h) != 0 {
        SetFocus(input(h));
    }
    redraw(h);
}
unsafe fn present(h: HWND) {
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
            let area = info.rcWork;
            SetWindowPos(
                h,
                HWND_TOPMOST,
                area.left + (area.right - area.left - WIDTH) / 2,
                area.top + (area.bottom - area.top - MAX_H).max(0) / 3,
                WIDTH,
                MAX_H,
                SWP_NOACTIVATE,
            );
        }
    }
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
    SetFocus(input(h));
    SendMessageW(input(h), 0xb1, 0, -1);
    redraw(h);
}
unsafe fn dismiss(h: HWND) {
    let can_hide = app(|p| p.in_tray || p.key.is_some());
    ShowWindow(h, if can_hide { SW_HIDE } else { SW_MINIMIZE });
    switch(h, 0, true);
}
unsafe fn use_item(h: HWND) {
    let Some(row) = app(|p| p.items.get(p.active).cloned()) else {
        return;
    };
    let done = match row.target {
        Target::Mode(n) => {
            switch(h, n, true);
            return;
        }
        Target::Command("settings") => {
            desktop::settings(h);
            return;
        }
        Target::Command("scan") => {
            app(|p| {
                if let Some(engine) = &p.engine {
                    (engine.refresh)();
                }
                p.query(true)
            });
            redraw(h);
            return;
        }
        Target::Command("quit") => {
            PostMessageW(h, WM_CLOSE, 0, 0);
            return;
        }
        Target::Command(action) => desktop::action(h, action),
        Target::Copy(value) => desktop::copy(h, &value),
        Target::Open(path) => {
            let ok = desktop::open(h, &path);
            if ok && row.symbol < 3 {
                app(|p| {
                    let key = simplify(p.text.trim());
                    if !key.is_empty() && !key.contains(':') {
                        if p.prefs.learned.len() >= 256 {
                            p.prefs.learned.clear()
                        }
                        p.prefs.learned.insert(key, path);
                        p.prefs.save();
                    }
                })
            }
            ok
        }
    };
    if done {
        dismiss(h)
    } else {
        app(|p| p.notice = "Không thực hiện được hoặc đã hủy".into());
        redraw(h)
    }
}
unsafe fn keyboard(h: HWND, key: u16) -> bool {
    if GetKeyState(VK_CONTROL as i32) < 0 {
        if (48..=52).contains(&key) {
            switch(h, (key - 48) as usize, true);
            return true;
        }
        match key {
            VK_OEM_COMMA => {
                desktop::settings(h);
                return true;
            }
            VK_RETURN => {
                if let Some(Target::Open(file)) =
                    app(|p| p.items.get(p.active).map(|row| row.target.clone()))
                    && std::path::Path::new(&file).is_absolute()
                    && desktop::reveal(&file)
                {
                    dismiss(h)
                }
                return true;
            }
            _ => {}
        }
    }
    match key {
        VK_ESCAPE => dismiss(h),
        VK_RETURN => use_item(h),
        VK_UP | VK_DOWN => {
            app(|p| p.select(if key == VK_DOWN { 1 } else { -1 }));
            redraw(h)
        }
        VK_TAB => {
            let step = if GetKeyState(VK_SHIFT as i32) < 0 {
                4
            } else {
                1
            };
            switch(h, app(|p| (p.category + step) % 5), false)
        }
        VK_F5 => {
            app(|p| {
                if let Some(s) = &p.engine {
                    (s.refresh)()
                }
                p.query(true)
            });
            redraw(h)
        }
        _ => return false,
    }
    true
}
unsafe fn pointer(h: HWND, msg: u32, lp: LPARAM) {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    let (start, stride, offset, len) = app(|p| {
        if p.is_home() {
            (109, 68, 0, 4)
        } else {
            (154, 59, p.first(), p.items.len())
        }
    });
    let row = if y >= start && y < start + stride * 5 {
        let i = offset + ((y - start) / stride) as usize;
        (i < len).then_some(i)
    } else {
        None
    };
    if msg == WM_MOUSEMOVE {
        if app(|p| {
            let old = p.over;
            p.over = row;
            old != row
        }) {
            redraw(h)
        }
        return;
    }
    if y < 86 {
        if x >= 608 {
            desktop::settings(h)
        } else {
            ReleaseCapture();
            SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        }
    } else if let Some(i) = row {
        app(|p| p.active = i);
        use_item(h)
    } else if !(app(|p| p.is_home()))
        && (106..150).contains(&y)
        && let Some(n) = view::TABS
            .iter()
            .position(|(left, w)| x >= *left && x < left + w)
    {
        switch(h, n, false)
    }
}
unsafe extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => view::paint(h),
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT => {
            let dc = w as HDC;
            let (base, fg) = view::edit_colors(app(|p| p.night));
            SetTextColor(dc, fg);
            SetBkColor(dc, base);
            SetDCBrushColor(dc, base);
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_COMMAND if (w & 65535) == EDIT as usize && w >> 16 == 0x300 => {
            let mut b = [0; 513];
            let n = GetWindowTextW(input(h), b.as_mut_ptr(), 513) as usize;
            app(|p| {
                p.text = String::from_utf16_lossy(&b[..n]);
                p.query(false)
            });
            redraw(h)
        }
        WM_SETFOCUS => {
            SetFocus(input(h));
        }
        WM_HOTKEY if w == 22 => {
            if !app(|p| p.modal) {
                if GetForegroundWindow() == h && IsWindowVisible(h) != 0 {
                    dismiss(h)
                } else {
                    present(h)
                }
            }
        }
        SUMMON => present(h),
        WM_ACTIVATEAPP if w == 0 && IsWindowVisible(h) != 0 && !app(|p| p.modal) => dismiss(h),
        WM_SETTINGCHANGE => {
            desktop::theme(h);
            redraw(h)
        }
        WM_LBUTTONDOWN if ((l >> 16) as i16) < 86 && (l as i16) < 608 => {
            ReleaseCapture();
            SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        }
        WM_MOUSEMOVE | WM_LBUTTONUP => pointer(h, m, l),
        WM_MOUSEWHEEL => {
            app(|p| p.select(if (w >> 16) as i16 > 0 { -1 } else { 1 }));
            redraw(h)
        }
        TRAY if w == 42 => match l as u32 {
            WM_LBUTTONUP => present(h),
            WM_RBUTTONUP => desktop::tray_menu(h),
            _ => {}
        },
        RESULTS => {
            app(|p| {
                if let Some(s) = &p.engine {
                    for (ticket, rows) in s.answers.try_iter() {
                        if ticket == p.query_id && !p.is_home() {
                            p.items = rows;
                            p.active = 0;
                            p.waiting = false;
                        }
                    }
                }
            });
            redraw(h)
        }
        PROGRESS => {
            app(|p| {
                if let Some(engine) = &p.engine {
                    let data = engine.lib.read().unwrap();
                    p.total = data.count;
                    p.ready = data.ready;
                }
                if !p.is_home()
                    && !p.waiting
                    && p.category <= 2
                    && p.active == 0
                    && !p.text.contains(':')
                    && (p.ready || p.last_check.elapsed() > Duration::from_millis(800))
                {
                    if let Some(engine) = &p.engine {
                        p.query_id = engine.run(p.category, p.text.clone(), &p.prefs, false);
                    }
                    p.last_check = Instant::now()
                }
            });
            if IsWindowVisible(h) != 0 {
                redraw(h)
            }
        }
        WM_DESTROY => {
            desktop::tray(h, NIM_DELETE);
            UnregisterHotKey(h, 22);
            PostQuitMessage(0)
        }
        _ if m != 0 && m == app(|p| p.taskbar) => desktop::tray(h, NIM_ADD),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
fn main() {
    unsafe {
        use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_SYSTEM_AWARE,
        );
        let class = wide(CLASS);
        let title = wide("Jarvis");
        let older = FindWindowW(class.as_ptr(), title.as_ptr());
        let silent = std::env::args_os().any(|s| s == "--background");
        if !older.is_null() {
            if !silent {
                SetForegroundWindow(older);
                PostMessageW(older, SUMMON, 0, 0);
            }
            return;
        }
        let module = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            hIcon: LoadIconW(module, 101usize as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN | WS_SYSMENU,
            10,
            10,
            WIDTH,
            MAX_H,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if h.is_null() {
            return;
        }
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            72,
            26,
            515,
            36,
            h,
            EDIT as _,
            module,
            null(),
        );
        let face = view::face(25, 400, false);
        SendMessageW(edit, WM_SETFONT, face as usize, 1);
        SendMessageW(edit, 0xc5, 500, 0);
        SendMessageW(edit, 0x1501, 1, wide("Tìm với Jarvis…").as_ptr() as isize);
        let settings = Prefs::read();
        let search = Search::launch(h as usize, &settings);
        app(|p| {
            p.prefs = settings;
            p.engine = Some(search);
            p.taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())
        });
        desktop::theme(h);
        desktop::shortcut(h);
        redraw(h);
        if !app(|p| p.in_tray || p.key.is_some()) {
            SetWindowLongPtrW(h, GWL_EXSTYLE, WS_EX_APPWINDOW as isize);
        }
        if !silent || app(|p| p.key.is_none()) {
            present(h)
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN && keyboard(h, msg.wParam as u16) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DeleteObject(face);
    }
}
