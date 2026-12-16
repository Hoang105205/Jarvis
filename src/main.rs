#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod desktop;
mod drag;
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
    over: Option<Hit>,
    pressed: Option<Hit>,
    drag_origin: Option<(i32, i32)>,
    wheel: i32,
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
            pressed: None,
            drag_origin: None,
            wheel: 0,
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
    fn select(&mut self, offset: isize) {
        if self.items.is_empty() {
            return;
        }
        self.active =
            (self.active as isize + offset).rem_euclid(self.items.len() as isize) as usize;
        self.over = None;
    }
    fn scroll(&mut self, delta: i32) {
        self.wheel += delta;
        let steps = self.wheel / 120;
        self.wheel %= 120;
        if steps != 0 {
            self.active = (self.active as i32 - steps)
                .clamp(0, self.items.len().saturating_sub(1) as i32)
                as usize;
            self.over = None;
        }
    }
    fn query(&mut self, reload: bool) {
        self.notice.clear();
        self.pressed = None;
        self.drag_origin = None;
        self.wheel = 0;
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
        if let Some(Hit::Row(i)) = self.over
            && self.items.get(i).is_some_and(drag::candidate)
        {
            return "Kéo để thả vào ứng dụng khác".into();
        }
        if !self.ready && (self.is_home() || self.category == 2 || self.category == 0) {
            return "Đang cập nhật tệp…".into();
        }
        if self.is_home() {
            return self.key.map_or("Jarvis".into(), |k| {
                format!("Jarvis   ·   {}", SHORTCUTS[k])
            });
        }
        if self.items.is_empty() {
            return "Không có kết quả".into();
        }
        format!("{} / {} kết quả", self.active + 1, self.items.len())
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
        let region = CreateRoundRectRgn(0, 0, WIDTH + 1, n + 1, 44, 44);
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
            VK_A => {
                SendMessageW(input(h), 0xb1, 0, -1);
                return true;
            }
            VK_OEM_COMMA => {
                desktop::settings(h);
                return true;
            }
            VK_RETURN => {
                reveal_selected(h);
                return true;
            }
            _ => {}
        }
    }
    match key {
        VK_ESCAPE => dismiss(h),
        VK_RETURN => use_item(h),
        VK_PRIOR | VK_NEXT => {
            app(|p| {
                p.active = if key == VK_PRIOR {
                    p.active.saturating_sub(5)
                } else {
                    (p.active + 5).min(p.items.len().saturating_sub(1))
                };
                p.over = None;
            });
            redraw(h)
        }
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
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Hit {
    Row(usize),
    Tab(usize),
    Clear,
    Settings,
    Home,
    Reveal,
}
const HEADER: i32 = 72;
const FOOT: i32 = 48;
impl Panel {
    fn layout(&self) -> (i32, i32) {
        if self.is_home() { (112, 56) } else { (122, 64) }
    }
    fn height(&self) -> i32 {
        if self.waiting && self.last_h >= 240 {
            return self.last_h;
        }
        let (start, step) = self.layout();
        start + step * self.items.len().clamp(1, 5) as i32 + FOOT + 6
    }
    fn can_reveal(&self) -> bool {
        matches!(self.items.get(self.active).map(|r| &r.target),Some(Target::Open(path)) if std::path::Path::new(path).is_absolute())
    }
    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        if !(10..WIDTH - 10).contains(&x) {
            return None;
        }
        if (14..58).contains(&y) {
            return match x {
                634..=680 => Some(Hit::Settings),
                590..=630 if !self.text.is_empty() => Some(Hit::Clear),
                12..=58 if !self.is_home() => Some(Hit::Home),
                _ => None,
            };
        }
        if !self.is_home() && (78..116).contains(&y) {
            return view::TABS
                .iter()
                .position(|&(l, w)| (l..l + w).contains(&x))
                .map(Hit::Tab);
        }
        if y >= self.height() - FOOT && self.can_reveal() && (408..596).contains(&x) {
            return Some(Hit::Reveal);
        }
        let (start, rh) = self.layout();
        let dy = y - start;
        if !(0..5 * rh).contains(&dy) {
            return None;
        }
        let i = self.first() + (dy / rh) as usize;
        (i < self.items.len()).then_some(Hit::Row(i))
    }
}
unsafe fn reveal_selected(h: HWND) {
    if let Some(Target::Open(file)) = app(|p| p.items.get(p.active).map(|row| row.target.clone()))
        && std::path::Path::new(&file).is_absolute()
        && desktop::reveal(&file)
    {
        dismiss(h)
    }
}
impl Panel {
    fn press(&mut self, x: i32, y: i32) -> bool {
        self.pressed = self.hit(x, y);
        self.drag_origin = match self.pressed {
            Some(Hit::Row(i)) if drag::candidate(&self.items[i]) => Some((x, y)),
            _ => None,
        };
        self.drag_origin.is_some()
    }
    fn take_drag(&mut self, x: i32, y: i32, dx: i32, dy: i32) -> Option<Row> {
        let (ox, oy) = self.drag_origin?;
        if (ox - x).abs() < dx && (oy - y).abs() < dy {
            return None;
        }
        self.drag_origin = None;
        let Hit::Row(i) = self.pressed.take()? else {
            return None;
        };
        self.items.get(i).cloned()
    }
}
unsafe fn pointer(h: HWND, msg: u32, w: WPARAM, lp: LPARAM) {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    let hit = app(|p| p.hit(x, y));
    if msg == WM_MOUSEMOVE {
        if w & 1 != 0
            && GetCapture() == h
            && let Some(row) = app(|p| {
                p.take_drag(
                    x,
                    y,
                    GetSystemMetrics(SM_CXDRAG),
                    GetSystemMetrics(SM_CYDRAG),
                )
            })
        {
            ReleaseCapture();
            drag::start(h, row);
            return;
        }
        if hit.is_some() {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
        }
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as _,
            dwFlags: TME_LEAVE,
            hwndTrack: h,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut track);
        if app(|p| std::mem::replace(&mut p.over, hit) != hit) {
            redraw(h)
        }
        return;
    }
    let pressed = app(|p| {
        p.drag_origin = None;
        p.pressed.take()
    });
    if GetCapture() == h {
        ReleaseCapture();
    }
    if pressed != hit {
        return;
    }
    match hit {
        Some(Hit::Row(i)) => {
            app(|p| p.active = i);
            use_item(h)
        }
        Some(Hit::Tab(i)) => switch(h, i, false),
        Some(Hit::Settings) => desktop::settings(h),
        Some(Hit::Clear) => switch(h, app(|p| p.category), true),
        Some(Hit::Home) => switch(h, 0, true),
        Some(Hit::Reveal) => reveal_selected(h),
        None => {}
    }
}
unsafe extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => view::paint(h),
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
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
            if app(|p| p.waiting) {
                SetTimer(h, 1, 125, None);
            } else {
                KillTimer(h, 1);
                redraw(h)
            }
        }
        WM_TIMER if w == 1 => {
            KillTimer(h, 1);
            if app(|p| p.waiting) {
                redraw(h)
            }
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
        0x02a3 => {
            if app(|p| p.over.take().is_some()) {
                redraw(h)
            }
        }
        WM_LBUTTONDOWN
            if ((l >> 16) as i16) < HEADER as i16
                && app(|p| p.hit(l as i16 as i32, (l >> 16) as i16 as i32).is_none()) =>
        {
            ReleaseCapture();
            SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        }
        WM_LBUTTONDOWN => {
            if app(|p| p.press(l as i16 as i32, (l >> 16) as i16 as i32)) {
                SetCapture(h);
            }
        }
        WM_CAPTURECHANGED => app(|p| {
            p.pressed = None;
            p.drag_origin = None;
        }),
        WM_MOUSEWHEEL if app(|p| p.pressed.is_some()) => {}
        WM_MOUSEMOVE | WM_LBUTTONUP => pointer(h, m, w, l),
        WM_MOUSEWHEEL => {
            app(|p| p.scroll((w >> 16) as i16 as i32));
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
                            if !p.waiting && (p.modal || p.active != 0 || p.pressed.is_some()) {
                                continue;
                            }
                            p.items = rows;
                            p.over = None;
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
                    p.ready = engine.lib.read().unwrap().ready;
                }
                if !p.is_home()
                    && !p.modal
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
        let _ole = drag::Ole::start().ok();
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
            60,
            20,
            528,
            34,
            h,
            EDIT as _,
            module,
            null(),
        );
        // GDI EDIT writes zero alpha on glass. Give the native control its
        // own opaque surface so the backdrop cannot wash out text or caret.
        let style = GetWindowLongPtrW(edit, GWL_EXSTYLE);
        SetWindowLongPtrW(edit, GWL_EXSTYLE, style | WS_EX_LAYERED as isize);
        if SetLayeredWindowAttributes(edit, 0, 255, LWA_ALPHA) == 0 {
            SetWindowLongPtrW(edit, GWL_EXSTYLE, style);
        }
        let face = view::face(26, 400, false);
        SendMessageW(edit, WM_SETFONT, face as usize, 1);
        SendMessageW(edit, 0xc5, 500, 0);
        SendMessageW(
            edit,
            0x1501,
            1,
            wide("Tìm kiếm với Jarvis").as_ptr() as isize,
        );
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
#[cfg(test)]
mod interaction {
    use super::*;
    #[test]
    fn quick_access_and_results_have_matching_targets() {
        let mut p = Panel::default();
        assert_eq!(p.hit(50, 140), Some(Hit::Row(0)));
        assert_eq!(p.hit(50, 310), Some(Hit::Row(3)));
        assert_eq!(p.hit(611, 36), None);
        p.text = "demo".into();
        p.items = vec![Row::link("demo.pdf", "Docs", 1, r"D:\Docs\demo.pdf"); 10];
        assert!(p.height() <= MAX_H);
        assert_eq!(p.hit(611, 36), Some(Hit::Clear));
        assert_eq!(p.hit(650, 36), Some(Hit::Settings));
        assert_eq!(p.hit(38, 36), Some(Hit::Home));
        assert_eq!(p.hit(265, 99), Some(Hit::Tab(2)));
        assert_eq!(p.hit(529, p.height() - 24), Some(Hit::Reveal));
        p.active = 7;
        assert_eq!(p.hit(50, 150), Some(Hit::Row(3)));
        assert_eq!(p.hit(50, 431), Some(Hit::Row(7)));
    }
    #[test]
    fn dragging_uses_pressed_file_and_consumes_click() {
        let mut p = Panel {
            text: "sample".into(),
            items: vec![
                Row::link("A", "", 1, r"D:\a.pdf"),
                Row::link("B", "", 1, r"D:\b.pdf"),
                Row::link("Web", "", 5, "https://example.com"),
            ],
            ..Default::default()
        };
        assert!(p.press(100, 210));
        assert!(p.take_drag(102, 211, 4, 4).is_none());
        assert_eq!(p.pressed, Some(Hit::Row(1)));
        assert_eq!(p.take_drag(100, 140, 4, 4).unwrap().title, "B");
        assert!(p.pressed.is_none());
        assert!(p.take_drag(50, 80, 4, 4).is_none());
        assert!(!p.press(100, 280));
    }
    #[test]
    fn touchpad_accumulates_and_wheel_stops_at_edges() {
        let mut p = Panel::default();
        p.scroll(120);
        assert_eq!(p.active, 0);
        p.scroll(-60);
        assert_eq!(p.active, 0);
        p.scroll(-60);
        assert_eq!(p.active, 1);
        p.scroll(-600);
        assert_eq!(p.active, 3);
        p.select(1);
        assert_eq!(p.active, 0);
    }
}
