#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod availability;
mod clips;
mod controls;
mod d2;
mod desktop;
mod drag;
mod menu;
mod preview;
mod preview_motion;
mod selection;
mod session;
mod settings;
mod view;
use jarvis::{Row, Target, wide};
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
const CLASS: &str = "Jarvis.HuyHoangLuu.Search.v3";
const TRAY: u32 = WM_APP + 51;
const SUMMON: u32 = WM_APP + 52;
const EDIT: i32 = 100;
const WIDTH: i32 = 694;
const MAX_H: i32 = 609;
const SHORTCUTS: [&str; 3] = ["Alt + Space", "Ctrl + Alt + Space", "Ctrl + Space"];
struct Panel {
    sel: selection::Selection,
    list: bool,
    require_choice: bool,
    clips: Option<clips::Clips>,
    focus: Option<clips::Focus>,
    entries: Vec<clips::Item>,
    filter: usize,
    clip_limit: i32,
    lookup_font: HFONT,
    clip_font: HFONT,
    clip_key: Option<usize>,
    last_width: i32,
    hover_preview: bool,
    hover_start: Option<(i32, i32)>,
    home_query: String,
    home_mode: usize,
    prefs: Prefs,
    availability: Option<availability::Availability>,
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
            sel: Default::default(),
            list: false,
            require_choice: false,
            clips: None,
            focus: None,
            entries: vec![],
            filter: 0,
            clip_key: None,
            clip_limit: menu::LIMIT,
            lookup_font: null_mut(),
            clip_font: null_mut(),
            last_width: 0,
            hover_preview: false,
            hover_start: None,
            home_query: String::new(),
            home_mode: 0,
            prefs: Prefs::default(),
            availability: None,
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
    fn en(&self) -> bool {
        self.prefs.extra["en"].as_bool().unwrap_or(false)
    }
    fn tr(&self, vi: &'static str, en: &'static str) -> &'static str {
        if self.en() { en } else { vi }
    }
    fn clip(&self) -> bool {
        self.category == 4
    }
    fn shelf(&self) -> bool {
        self.category == 5
    }
    fn width(&self) -> i32 {
        if self.clip() { menu::WIDTH } else { WIDTH }
    }
    fn visible_rows(&self) -> usize {
        if self.clip() {
            self.menu_range().len().max(1)
        } else {
            5
        }
    }
    fn is_home(&self) -> bool {
        self.category == 0 && self.text.trim().is_empty()
    }
    fn shortcuts(&self) -> bool {
        self.is_home()
            && self
                .items
                .iter()
                .all(|r| matches!(r.target, Target::Mode(_)))
    }
    fn first(&self) -> usize {
        if self.clip() {
            self.menu_range().start
        } else {
            self.active.saturating_sub(4)
        }
    }
    fn config(&self) -> clips::Config {
        let v = &self.prefs.extra;
        clips::Config {
            mode: v["mode"].as_u64().unwrap_or(0).min(2) as u8,
            english: self.en(),
            paused: v["paused"].as_bool().unwrap_or(false),
            ignore: v["ignore"]
                .as_str()
                .unwrap_or("1Password.exe, KeePass.exe, KeePassXC.exe, Bitwarden.exe")
                .into(),
            limit: v["limit"].as_u64().unwrap_or(500).clamp(10, 5000) as usize,
            days: v["days"].as_u64().unwrap_or(30).clamp(1, 365),
            mib: v["mib"].as_u64().unwrap_or(200).clamp(5, 512) as usize,
        }
    }
    fn batch(&self) -> Vec<Row> {
        if self.shelf() && self.sel.len() == 0 {
            self.items.clone()
        } else {
            self.sel.batch(&self.items, self.active)
        }
    }
    fn query(&mut self, reload: bool) {
        self.require_choice = false;
        self.notice.clear();
        self.pressed = None;
        self.drag_origin = None;
        self.wheel = 0;
        self.over = None;
        self.active = 0;
        self.list = false;
        self.sel.clear();
        self.waiting = !self.is_home() && !self.shelf();
        self.items.clear();
        self.entries.clear();
        if self.clip() {
            if let Some(c) = &mut self.clips {
                self.query_id = c.search(&self.text, self.filter, reload);
            }
        } else if self.shelf() {
            self.items = jarvis::catalog::filter(&self.sel.shelf, &self.text);
            if self.text.is_empty() {
                self.items = self.sel.shelf.clone();
            }
            if let Some(v) = &mut self.availability {
                v.request(&self.items)
            }
        } else {
            if self.is_home() {
                self.items = self.prefs.home();
            }
            if let Some(engine) = &self.engine {
                self.query_id = engine.run(self.category, self.text.clone(), &self.prefs, reload)
            }
        }
    }
    fn clip_hint(&self) -> &str {
        if self.waiting {
            self.tr("Đang tìm…", "Searching…")
        } else if !self.notice.is_empty() {
            &self.notice
        } else if self.filter > 0 || !self.text.is_empty() {
            self.tr("Không có mục phù hợp", "No matching clips")
        } else if self.config().mode == 0 {
            self.tr(
                "Chưa có văn bản hoặc ảnh trong lịch sử Windows",
                "No text or images in Windows history",
            )
        } else {
            self.tr("Sao chép để thêm mục mới", "Copy something to get started")
        }
    }
    fn status(&self) -> String {
        if self.clip()
            && self.items.is_empty()
            && !self.notice.is_empty()
            && self.config().mode == 0
        {
            return "Windows · Win + V".into();
        }
        if !self.notice.is_empty() {
            return self.notice.clone();
        }
        if self.waiting {
            return self.tr("Đang tìm…", "Searching…").into();
        }
        if self.clip() {
            let c = self.config();
            if c.paused && c.mode != 0 {
                return self.tr("Đã tạm dừng", "Paused").into();
            }
            return format!(
                "{}  ·  {}",
                [
                    "Windows",
                    self.tr("Phiên", "Session"),
                    self.tr("Mã hóa", "Encrypted")
                ][c.mode as usize],
                self.items.len()
            );
        }
        if self.sel.len() > 0 {
            return format!("{} {}", self.sel.len(), self.tr("đã chọn", "selected"));
        }
        if self.shelf() {
            return format!(
                "{} {}",
                self.items.len(),
                self.tr("mục trong khay", "on shelf")
            );
        }
        if let Some(Hit::Row(i)) = self.over
            && self.items.get(i).is_some_and(drag::candidate)
        {
            return self.tr("Kéo để đính kèm", "Drag to attach").into();
        }
        if !self.ready && (self.category == 0 || self.category == 2) {
            return self.tr("Đang cập nhật tệp…", "Indexing files…").into();
        }
        if self.is_home() {
            return self
                .key
                .map_or("Jarvis".into(), |k| format!("Jarvis     {}", SHORTCUTS[k]));
        }
        if self.items.is_empty() {
            return self.tr("Không có kết quả", "No matches").into();
        }
        format!("{} {}", self.items.len(), self.tr("kết quả", "results"))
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
}
thread_local! {static UI:RefCell<Panel>=RefCell::new(Panel::default());}
fn app<T>(f: impl FnOnce(&mut Panel) -> T) -> T {
    UI.with(|v| f(&mut v.borrow_mut()))
}

unsafe fn redraw(h: HWND) {
    let resize = app(|p| {
        let n = p.height();
        if n == p.last_h && p.last_width == p.width() {
            None
        } else {
            p.last_h = n;
            p.last_width = p.width();
            Some((n, p.last_width))
        }
    });
    if let Some((n, width)) = resize {
        let radius = if width == menu::WIDTH { 26 } else { 40 };
        let region = CreateRoundRectRgn(0, 0, width + 1, n + 1, radius, radius);
        if SetWindowRgn(h, region, 1) == 0 {
            DeleteObject(region);
        }
    }
    InvalidateRect(h, null(), 0);
}
unsafe fn input(h: HWND) -> HWND {
    GetDlgItem(h, EDIT)
}
use controls::{dismiss, keyboard, present, switch};
unsafe fn use_item(h: HWND) {
    if app(|p| p.clip()) {
        controls::clip_copy(h, false, false);
        return;
    }
    if app(|p| p.sel.len() > 0) {
        controls::copy(h, false);
        return;
    }
    let Some(row) = app(|p| p.items.get(p.active).cloned()) else {
        return;
    };
    let done = match row.target.clone() {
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
                    p.prefs.record(&p.text, &row, 4);
                    p.prefs.save();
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
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Hit {
    Row(usize),
    Tab(usize),
    Clear,
    Settings,
    Home,
    Reveal,
    Shelf,
    Add,
    Copy,
    Preview(usize),
    Toggle(usize),
    Filter,
    Pin(usize),
    ClearShelf,
}
const HEADER: i32 = 72;
const FOOT: i32 = 48;
impl Panel {
    fn layout(&self) -> (i32, i32) {
        if self.clip() {
            (menu::TOP, menu::ROW)
        } else if self.shortcuts() {
            (110, 52)
        } else if self.is_home() || self.shelf() {
            (110, 64)
        } else {
            (122, 64)
        }
    }
    fn height(&self) -> i32 {
        if self.clip() {
            return self.menu_height();
        }
        if self.waiting && self.last_h >= 240 {
            return self.last_h;
        }
        let (start, step) = self.layout();
        start + step * self.items.len().clamp(1, self.visible_rows()) as i32 + FOOT + 6
    }
    fn can_reveal(&self) -> bool {
        !self.clip()
            && matches!(self.items.get(self.active).map(|r| &r.target),Some(Target::Open(path)) if std::path::Path::new(path).is_absolute())
    }
    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        if !(10..self.width() - 10).contains(&x) {
            return None;
        }
        if self.clip() {
            return self.menu_hit(x, y);
        } else if (14..58).contains(&y) {
            return match x {
                634..=680 => Some(Hit::Settings),
                590..=630 if !self.text.is_empty() => Some(Hit::Clear),
                12..=58 if !self.is_home() => Some(Hit::Home),
                _ => None,
            };
        }
        if !self.is_home() && self.category < 4 && (78..116).contains(&y) {
            return view::TABS
                .iter()
                .position(|&(l, w)| (l..l + w).contains(&x))
                .map(Hit::Tab);
        }
        if !self.clip() && y >= self.height() - FOOT {
            if (195..295).contains(&x) && !self.sel.shelf.is_empty() {
                return Some(Hit::Shelf);
            }
            if (300..398).contains(&x) && self.items.get(self.active).is_some_and(drag::candidate) {
                return Some(Hit::Copy);
            }
            if (400..494).contains(&x)
                && !self.shelf()
                && self.items.get(self.active).is_some_and(drag::candidate)
            {
                return Some(Hit::Add);
            }
        }
        if self.shelf() && (76..110).contains(&y) && x > 550 {
            return Some(Hit::ClearShelf);
        }
        if y >= self.height() - FOOT
            && self.can_reveal()
            && self.items.get(self.active).is_some_and(drag::candidate)
            && (500..622).contains(&x)
        {
            return Some(Hit::Reveal);
        }
        let (start, rh) = self.layout();
        let dy = y - start;
        if !(0..self.visible_rows() as i32 * rh).contains(&dy) {
            return None;
        }
        let i = self.first() + (dy / rh) as usize;
        let r = self.items.get(i)?;
        if !self.clip() && drag::candidate(r) {
            if (575..622).contains(&x) {
                return Some(Hit::Preview(i));
            }
            if x >= 622 {
                return Some(Hit::Toggle(i));
            }
        }
        Some(Hit::Row(i))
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
    fn hover_target(&self, hit: Option<Hit>) -> Option<usize> {
        if self.modal || self.pressed.is_some() || self.prefs.extra["hover"] == false {
            return None;
        }
        match hit {
            Some(Hit::Row(i) | Hit::Preview(i))
                if self
                    .items
                    .get(i)
                    .is_some_and(|r| self.clip() || drag::candidate(r)) =>
            {
                Some(i)
            }
            _ => None,
        }
    }
    fn press(&mut self, x: i32, y: i32) -> bool {
        self.pressed = self.hit(x, y);
        self.drag_origin = match self.pressed {
            Some(Hit::Row(i))
                if self.clip() && self.entries.get(i).is_some_and(|e| !e.files.is_empty()) =>
            {
                Some((x, y))
            }
            Some(Hit::Row(i)) if !self.clip() && drag::candidate(&self.items[i]) => Some((x, y)),
            _ => None,
        };
        self.drag_origin.is_some()
    }
    fn drag_group(&mut self, row: Row) -> Vec<Row> {
        if !self.sel.selected(&row) {
            self.sel.clear();
            return vec![row];
        }
        self.batch()
    }
    fn take_drag(&mut self, x: i32, y: i32, dx: i32, dy: i32) -> Option<drag::Payload> {
        let (ox, oy) = self.drag_origin?;
        if (ox - x).abs() < dx && (oy - y).abs() < dy {
            return None;
        }
        self.drag_origin = None;
        let Hit::Row(i) = self.pressed.take()? else {
            return None;
        };
        if self.clip() {
            return Some(drag::Payload::History(self.entries.get(i)?.files.clone()));
        }
        let row = self.items.get(i)?.clone();
        Some(drag::Payload::Lookup(self.drag_group(row)))
    }
}
unsafe fn pointer(h: HWND, msg: u32, w: WPARAM, lp: LPARAM) {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    let hit = app(|p| p.hit(x, y));
    if msg == WM_MOUSEMOVE {
        if w & 1 != 0
            && GetCapture() == h
            && let Some(payload) = app(|p| {
                p.take_drag(
                    x,
                    y,
                    GetSystemMetrics(SM_CXDRAG),
                    GetSystemMetrics(SM_CYDRAG),
                )
            })
        {
            ReleaseCapture();
            controls::hide_preview(h);
            drag::start(h, payload);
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
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt) != 0
            && app(|p| {
                if p.hover_start == Some((pt.x, pt.y)) {
                    true
                } else {
                    p.hover_start = None;
                    false
                }
            })
        {
            return;
        }
        let (old, new) = app(|p| {
            let prior = p.over;
            p.over = hit;
            (prior, p.hover_target(hit))
        });
        if old != hit {
            KillTimer(h, 3);
            if new.is_none() || app(|p| p.hover_target(old)) != new {
                KillTimer(h, 2);
                if new.is_none() && app(|p| p.hover_preview) {
                    SetTimer(h, 3, 180, None);
                } else if app(|p| std::mem::take(&mut p.hover_preview)) {
                    preview::fade();
                }
                if new.is_some() && w & 1 == 0 && !preview::visible() {
                    SetTimer(h, 2, 350, None);
                }
            }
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
        Some(Hit::Row(i)) => controls::click_row(h, i),
        Some(Hit::Tab(i)) => switch(h, i, false),
        Some(Hit::Settings) => desktop::settings(h),
        Some(Hit::Clear) => switch(h, app(|p| p.category), true),
        Some(Hit::Home) => {
            if app(|p| p.shelf()) {
                controls::shelf(h)
            } else {
                switch(h, 0, true)
            }
        }
        Some(Hit::Shelf) => controls::shelf(h),
        Some(Hit::Add) => controls::stash(h),
        Some(Hit::Copy) => controls::copy(h, false),
        Some(Hit::ClearShelf) => controls::remove(h, true),
        Some(Hit::Filter) => controls::filter(h, 1),
        Some(Hit::Pin(i)) => controls::pin(h, i, false),
        Some(Hit::Toggle(i)) => controls::toggle(h, i, false),
        Some(Hit::Preview(i)) => {
            if preview::visible() && app(|p| p.active == i && !p.hover_preview) {
                controls::close_preview(h)
            } else {
                app(|p| {
                    p.active = i;
                    p.list = true;
                });
                controls::show_preview(h, i, false);
                redraw(h)
            }
        }
        Some(Hit::Reveal) => reveal_selected(h),
        None => {}
    }
}
unsafe extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        drag::COPIED => drag::finish_copy(h),
        clips::UPDATE if w == 1 => desktop::notify(
            h,
            app(|p| p.tr("Nhấn Ctrl + V để dán", "Press Ctrl + V to paste")),
        ),
        clips::UPDATE => controls::events(h),
        WM_CLIPBOARDUPDATE => app(|p| {
            if let Some(c) = &mut p.clips {
                c.changed()
            }
        }),
        WM_TIMER if w == 3 => {
            if !preview::under_pointer() {
                KillTimer(h, 3);
                if app(|p| std::mem::take(&mut p.hover_preview)) {
                    preview::fade();
                }
            }
        }
        WM_TIMER if w == 2 => {
            KillTimer(h, 2);
            if let Some(i) = app(|p| p.hover_target(p.over))
                && IsWindowVisible(h) != 0
                && GetForegroundWindow() == h
                && GetAsyncKeyState(VK_LBUTTON as i32) >= 0
                && !preview::visible()
            {
                controls::show_preview(h, i, true);
            }
        }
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
            controls::hide_preview(h);
            let mut b = [0; 513];
            let n = GetWindowTextW(input(h), b.as_mut_ptr(), 513) as usize;
            let text = String::from_utf16_lossy(&b[..n]);
            if app(|p| p.text == text) {
                return 0;
            }
            app(|p| {
                p.text = text;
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
        WM_HOTKEY if w == 22 || w == 23 => {
            if !app(|p| p.modal) {
                if GetForegroundWindow() == h
                    && IsWindowVisible(h) != 0
                    && app(|p| p.clip() == (w == 23))
                {
                    dismiss(h)
                } else {
                    controls::launch(h, w == 23)
                }
            }
        }
        SUMMON => controls::launch(h, w == 1),
        WM_ACTIVATEAPP if w == 0 && IsWindowVisible(h) != 0 && !app(|p| p.modal) => dismiss(h),
        WM_SETTINGCHANGE => {
            desktop::theme(h);
            redraw(h)
        }
        0x02a3 => {
            KillTimer(h, 2);
            if app(|p| p.hover_preview) {
                SetTimer(h, 3, 200, None);
            }
            if app(|p| p.over.take().is_some()) {
                redraw(h)
            }
        }
        WM_LBUTTONDOWN
            if ((l >> 16) as i16) < app(|p| if p.clip() { menu::TOP } else { HEADER }) as i16
                && app(|p| p.hit(l as i16 as i32, (l >> 16) as i16 as i32).is_none()) =>
        {
            ReleaseCapture();
            SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        }
        WM_LBUTTONDOWN => {
            KillTimer(h, 2);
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
            KillTimer(h, 2);
            if app(|p| std::mem::take(&mut p.hover_preview)) {
                preview::fade();
            }
            app(|p| p.scroll((w >> 16) as i16 as i32));
            if preview::visible() {
                controls::show_preview(h, app(|p| p.active), false)
            }
            redraw(h)
        }
        availability::UPDATE => {
            app(|p| {
                if let Some(a) = &mut p.availability {
                    a.receive()
                }
            });
            redraw(h)
        }
        TRAY if w == 42 && !app(|p| p.modal) => match l as u32 {
            WM_LBUTTONUP => present(h),
            WM_RBUTTONUP => desktop::tray_menu(h),
            _ => {}
        },
        RESULTS => {
            app(|p| {
                if let Some(s) = &p.engine {
                    for (ticket, rows) in s.answers.try_iter() {
                        if ticket == p.query_id && !p.is_home() && p.category < 4 {
                            if !p.waiting
                                && (p.modal
                                    || p.sel.len() > 0
                                    || p.hover_preview
                                    || p.list
                                    || p.active != 0
                                    || p.pressed.is_some())
                            {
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
        WM_NCDESTROY => {
            let font = app(|p| std::mem::replace(&mut p.clip_font, null_mut()));
            if !font.is_null() {
                DeleteObject(font);
            }
            return DefWindowProcW(h, m, w, l);
        }
        WM_DESTROY => {
            desktop::tray(h, NIM_DELETE);
            preview::hide();
            app(|p| p.clips = None);
            UnregisterHotKey(h, 22);
            UnregisterHotKey(h, 23);
            PostQuitMessage(0)
        }
        _ if m != 0 && m == app(|p| p.taskbar) => desktop::tray(h, NIM_ADD),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
unsafe fn ime_active(edit: HWND) -> bool {
    use windows_sys::Win32::UI::Input::Ime::*;
    let ctx = ImmGetContext(edit);
    if ctx.is_null() {
        return false;
    }
    let active = ImmGetCompositionStringW(ctx, GCS_COMPSTR, null_mut(), 0) > 0;
    ImmReleaseContext(edit, ctx);
    active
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
                PostMessageW(
                    older,
                    SUMMON,
                    std::env::args_os().any(|v| v == "--clipboard") as usize,
                    0,
                );
            }
            return;
        }
        let Some((h, face)) = make_window(&class, &title) else {
            return;
        };
        let settings = Prefs::read();
        let search = Search::launch(h as usize, &settings);
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        app(|p| {
            p.prefs = settings;
            p.availability = Some(availability::Availability::new(h));
            p.engine = Some(search);
            p.taskbar = taskbar;
        });
        let clips = clips::Clips::new(h, app(|p| p.config()));
        app(|p| {
            p.clips = Some(clips);
            p.query(false);
        });
        controls::sync_header(h);
        desktop::theme(h);
        desktop::shortcut(h);
        redraw(h);
        if !app(|p| p.in_tray || p.key.is_some()) {
            SetWindowLongPtrW(h, GWL_EXSTYLE, WS_EX_APPWINDOW as isize);
        }
        if !silent || app(|p| p.key.is_none()) {
            controls::launch(h, std::env::args_os().any(|v| v == "--clipboard"))
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd == input(h) && msg.message == WM_LBUTTONDOWN {
                app(|p| p.list = false)
            }
            if (msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN)
                && !app(|p| p.modal)
                && !ime_active(input(h))
                && keyboard(h, msg.wParam as u16)
            {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DeleteObject(face);
    }
}
unsafe fn make_window(class: &[u16], title: &[u16]) -> Option<(HWND, HFONT)> {
    let module = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        style: CS_DROPSHADOW,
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
        return None;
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
    let compact = view::face(16, 400, false);
    app(|p| {
        p.lookup_font = face;
        p.clip_font = compact;
    });
    SendMessageW(edit, WM_SETFONT, face as usize, 1);
    SendMessageW(edit, 0xc5, 500, 0);
    SendMessageW(
        edit,
        0x1501,
        1,
        wide("Tìm kiếm với Jarvis").as_ptr() as isize,
    );

    Some((h, face))
}
#[cfg(test)]
mod smoke;
#[cfg(test)]
mod interaction {
    use super::*;
    #[test]
    fn hover_only_for_files_and_never_during_drag() {
        let mut p = Panel {
            items: vec![
                Row::link("memo", "", 1, r"D:\memo.txt"),
                Row::link("web", "", 5, "https://example.org"),
            ],
            ..Default::default()
        };
        assert_eq!(p.hover_target(Some(Hit::Row(0))), Some(0));
        assert_eq!(p.hover_target(Some(Hit::Row(1))), None);
        p.pressed = Some(Hit::Row(0));
        assert_eq!(p.hover_target(Some(Hit::Row(0))), None);
        p.pressed = None;
        p.prefs.extra = serde_json::json!({"hover":false});
        assert_eq!(p.hover_target(Some(Hit::Row(0))), None);
    }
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
        assert!(
            matches!(p.take_drag(100,140,4,4),Some(drag::Payload::Lookup(rows)) if rows[0].title=="B")
        );
        assert!(p.pressed.is_none());
        assert!(p.take_drag(50, 80, 4, 4).is_none());
        assert!(!p.press(100, 280));
        p.category = 4;
        let files = vec![r"D:\test\a.pdf".to_owned(), r"D:\other\a.pdf".to_owned()];
        p.entries = vec![clips::Item {
            id: 1,
            row: p.items[0].clone(),
            text: String::new(),
            files: files.clone(),
            image: None,
            pinned: false,
        }];
        assert!(p.press(100, menu::TOP + 10));
        assert!(
            matches!(p.take_drag(100,150,4,4),Some(drag::Payload::History(paths)) if paths==files)
        );
        assert!(p.pressed.is_none());
    }
    #[test]
    fn history_error_is_not_an_empty_history() {
        let p = Panel {
            category: 4,
            items: Vec::new(),
            notice: "Cannot read Windows history".into(),
            ..Default::default()
        };
        assert_eq!(p.clip_hint(), p.notice);
        assert_eq!(p.status(), "Windows · Win + V");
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
