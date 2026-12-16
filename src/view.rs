use super::*;
pub const TABS: [(i32, i32); 5] = [(18, 85), (112, 119), (240, 75), (324, 110), (443, 121)];
fn bgr(hex: u32) -> u32 {
    (hex.swap_bytes() >> 8) & 0xffffff
}
pub fn edit_colors(night: bool) -> (u32, u32) {
    if night {
        (bgr(0x141929), bgr(0xf1f6ff))
    } else {
        (bgr(0xf9fcff), bgr(0x172339))
    }
}
pub unsafe fn face(size: i32, weight: i32, icons: bool) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        4,
        0,
        wide(if icons {
            "Segoe MDL2 Assets"
        } else {
            "Segoe UI"
        })
        .as_ptr(),
    )
}
struct Canvas {
    dc: HDC,
    small: HFONT,
    body: HFONT,
    heading: HFONT,
    sign: HFONT,
    bright: u32,
    muted: u32,
    edge: u32,
    panel: u32,
    active: u32,
    accent: u32,
    chip: u32,
}
impl Canvas {
    unsafe fn new(dc: HDC, dark: bool) -> Self {
        let pair = |day, night| bgr(if dark { night } else { day });
        Self {
            dc,
            small: face(14, 400, false),
            body: face(17, 600, false),
            heading: face(21, 500, false),
            sign: face(21, 400, true),
            bright: edit_colors(dark).1,
            muted: pair(0x465571, 0xc2cce4),
            edge: pair(0xb9cadf, 0x59647c),
            panel: pair(0xf4f7ff, 0x181d30),
            active: pair(0xd8e7ff, 0x38466c),
            accent: pair(0x254eb1, 0x7ff4da),
            chip: pair(0xffffff, 0x303954),
        }
    }
    unsafe fn box_at(&self, region: [i32; 4], radius: i32, color: u32) {
        let [x, y, w, h] = region;
        SetDCBrushColor(self.dc, color);
        RoundRect(self.dc, x, y, x + w + 1, y + h + 1, radius, radius);
    }
    unsafe fn text(&self, region: [i32; 4], t: &str, font: HFONT, color: u32, center: bool) {
        let [x, y, w, h] = region;
        let mut bounds = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        SetTextColor(self.dc, color);
        SelectObject(self.dc, font);
        let flags = DT_SINGLELINE
            | DT_END_ELLIPSIS
            | DT_NOPREFIX
            | DT_VCENTER
            | if center { DT_CENTER } else { 0 };
        DrawTextW(self.dc, wide(t).as_ptr(), -1, &mut bounds, flags);
    }
    unsafe fn key(&self, x: i32, y: i32, w: i32, label: &str) {
        self.box_at([x, y, w, 28], 14, self.edge);
        self.box_at([x + 1, y + 1, w - 2, 26], 12, self.chip);
        self.text([x, y, w, 27], label, self.small, self.bright, true)
    }
    unsafe fn badge(&self, x: i32, y: i32, id: usize) {
        let (base, mark) = match id {
            0 => (0x6256ce, "\u{eCAA}"),
            1 => (0x2273cf, "\u{e8a5}"),
            2 => (0x117fb4, "\u{e8b7}"),
            3 => (0x9639b2, "\u{e945}"),
            4 => (0x007f83, "\u{e8c8}"),
            5 => (0x1874b6, "\u{e774}"),
            _ => (0x167f68, "\u{e8ef}"),
        };
        self.box_at([x, y, 40, 40], 20, bgr(0xa2bbe7));
        self.box_at([x + 1, y + 1, 38, 38], 18, bgr(base));
        if id == 0 {
            for a in [9, 21] {
                for b in [9, 21] {
                    self.box_at([x + a, y + b, 10, 10], 6, 0xffffff);
                    self.box_at([x + a + 2, y + b + 2, 6, 6], 3, bgr(base));
                }
            }
        } else if id == 2 {
            self.box_at([x + 9, y + 11, 11, 7], 5, 0xffffff);
            self.box_at([x + 9, y + 14, 23, 16], 5, 0xffffff);
            self.box_at([x + 11, y + 18, 19, 10], 3, bgr(base));
        } else {
            self.text([x, y, 40, 40], mark, self.sign, 0xffffff, true)
        }
    }
    unsafe fn draw(&self, s: &Panel) {
        let h = s.height();
        let top = edit_colors(s.night).0;
        self.box_at([0, 0, WIDTH, 86], 86, self.edge);
        self.box_at([1, 1, WIDTH - 2, 84], 84, top);
        let mark = LoadImageW(
            GetModuleHandleW(null()),
            101usize as _,
            IMAGE_ICON,
            40,
            40,
            LR_SHARED,
        ) as HICON;
        DrawIconEx(self.dc, 22, 23, mark, 40, 40, 0, null_mut(), DI_NORMAL);
        self.text([611, 18, 61, 50], "\u{e713}", self.sign, self.muted, true);
        self.box_at([0, 98, WIDTH, h - 98], 56, self.edge);
        self.box_at([1, 99, WIDTH - 2, h - 100], 55, self.panel);
        if !s.is_home() {
            for (i, &(x, w)) in TABS.iter().enumerate() {
                let active = i == s.category;
                self.box_at(
                    [x, 112, w, 31],
                    31,
                    if active { self.accent } else { self.edge },
                );
                self.box_at(
                    [x + 1, 113, w - 2, 29],
                    29,
                    if active { self.active } else { self.chip },
                );
                self.text(
                    [x, 112, w, 31],
                    session::MODES[i],
                    self.small,
                    if active { self.accent } else { self.bright },
                    true,
                )
            }
            self.text([576, 112, 98, 31], "Tab  ⇥", self.small, self.muted, true);
        }
        if s.items.is_empty() {
            self.text(
                [20, 154, WIDTH - 40, 55],
                if s.waiting {
                    "Đang tìm…"
                } else if !s.ready {
                    "Đang lập chỉ mục trên các ổ đĩa…"
                } else {
                    "Chưa tìm thấy · Thử từ khóa khác hoặc nhấn F5"
                },
                self.body,
                self.muted,
                true,
            );
        }
        for (i, row) in s.items.iter().enumerate().skip(s.first()).take(5) {
            let main = s.is_home();
            let rh = if main { 68 } else { 59 };
            let y = if main { 109 } else { 154 } + rh * (i - s.first()) as i32;
            if i == s.active || s.over == Some(i) {
                self.box_at(
                    [12, y + 1, WIDTH - 24, rh - 3],
                    32,
                    if i == s.active {
                        self.active
                    } else {
                        self.chip
                    },
                );
                if i == s.active {
                    self.box_at([14, y + rh / 2 - 10, 3, 20], 3, self.accent);
                }
            }
            self.badge(30, y + rh / 2 - 20, row.symbol);
            if main {
                self.text(
                    [89, y, 440, rh],
                    &row.title,
                    self.heading,
                    self.bright,
                    false,
                );
                self.key(577, y + 20, 48, "Ctrl");
                self.key(632, y + 20, 31, &(i + 1).to_string());
            } else {
                self.text(
                    [84, y + 4, 497, 25],
                    &row.title,
                    self.body,
                    self.bright,
                    false,
                );
                self.text(
                    [85, y + 29, 502, 22],
                    &row.detail,
                    self.small,
                    self.muted,
                    false,
                );
                if i == s.active {
                    self.key(607, y + 15, 56, "Enter")
                }
            }
        }
        self.text(
            [29, h - 39, 413, 30],
            &s.status(),
            self.small,
            self.muted,
            false,
        );
        self.text(
            [465, h - 39, 212, 30],
            "Ctrl + ,   Cài đặt     Esc   Ẩn",
            self.small,
            self.muted,
            true,
        );
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            for f in [self.small, self.body, self.heading, self.sign] {
                DeleteObject(f);
            }
        }
    }
}
fn pixel_tint(c: u32, a: u32) -> u32 {
    (a << 24) | ((((c & 0xff00ff) * a) >> 8) & 0xff00ff) | ((((c & 0xff00) * a) >> 8) & 0xff00)
}
unsafe fn render(out: HDC, s: &Panel, preview: bool) {
    let h = s.height();
    let dc = CreateCompatibleDC(out);
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = 40;
    info.bmiHeader.biWidth = WIDTH;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut raw = null_mut();
    let bitmap = CreateDIBSection(dc, &info, 0, &mut raw, null_mut(), 0);
    if raw.is_null() {
        DeleteDC(dc);
        return;
    }
    let original = SelectObject(dc, bitmap);
    let checkpoint = SaveDC(dc);
    SelectObject(dc, GetStockObject(DC_BRUSH));
    SelectObject(dc, GetStockObject(NULL_PEN));
    SetBkMode(dc, TRANSPARENT as _);
    let painter = Canvas::new(dc, s.night);
    painter.draw(s);
    if preview {
        let font = face(25, 400, false);
        painter.text(
            [72, 24, 515, 38],
            if s.text.is_empty() {
                "Tìm với Jarvis…"
            } else {
                &s.text
            },
            font,
            if s.text.is_empty() {
                painter.muted
            } else {
                painter.bright
            },
            false,
        );
        SelectObject(dc, painter.small);
        DeleteObject(font);
    }
    GdiFlush();
    let buf = std::slice::from_raw_parts_mut(raw.cast::<u32>(), (WIDTH * h) as usize);
    if s.glass || preview {
        for px in buf.iter_mut() {
            let value = *px & 0xffffff;
            *px = match value {
                0x181d30 => pixel_tint(value, 172),
                0xf4f7ff => pixel_tint(value, 210),
                0xd8e7ff | 0x38466c => pixel_tint(value, 216),
                0x59647c | 0xb9cadf => pixel_tint(0xc6e3ff, 125),
                _ => value | 0xff000000,
            }
        }
    }
    if preview {
        sample(buf, h, s)
    } else {
        BitBlt(out, 0, 0, WIDTH, h, dc, 0, 0, SRCCOPY);
    }
    RestoreDC(dc, checkpoint);
    SelectObject(dc, original);
    DeleteObject(bitmap);
    DeleteDC(dc);
}
pub unsafe fn paint(h: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(h, &mut ps);
    app(|s| render(dc, s, false));
    EndPaint(h, &ps);
}
#[cfg(not(test))]
fn sample(_: &mut [u32], _: i32, _: &Panel) {}
#[cfg(test)]
fn sample(buf: &mut [u32], h: i32, s: &Panel) {
    let w = WIDTH + 88;
    let height = h + 78;
    let mut bytes = vec![0u8; 54];
    bytes[..2].copy_from_slice(b"BM");
    for (i, n) in [
        (2, w * height * 4 + 54),
        (10, 54),
        (14, 40),
        (18, w),
        (22, -height),
        (26, 0x200001),
    ] {
        bytes[i..i + 4].copy_from_slice(&n.to_le_bytes());
    }
    for j in 0..height {
        for i in 0..w {
            let x = i - 44;
            let y = j - 39;
            let inside = |top: i32, bottom: i32, r: i32| {
                let dx = x - x.clamp(r, WIDTH - r);
                let dy = y - y.clamp(top + r, bottom - r);
                dx * dx + dy * dy < r * r
            };
            let fg = if inside(0, 86, 43) || inside(98, h, 28) {
                buf[(y * WIDTH + x) as usize]
            } else {
                0
            };
            let u = i as f32 / w as f32;
            let v = j as f32 / height as f32;
            let a = (-((u - 0.08).powi(2) + (v - 0.18).powi(2)) * 5.).exp();
            let b = (-((u - 0.84).powi(2) + (v - 0.81).powi(2)) * 6.).exp();
            let bg = if s.night {
                [
                    39. + 96. * a + 130. * b,
                    17. + 95. * a + 18. * b,
                    8. + 15. * a + 70. * b,
                ]
            } else {
                [
                    250. - 8. * a,
                    221. + 26. * a - 62. * b,
                    184. - 70. * a + 34. * b,
                ]
            };
            for (k, channel) in bg.iter().enumerate() {
                bytes.push(
                    (((fg >> (k * 8)) & 255) as f32 + channel * (1. - (fg >> 24) as f32 / 255.))
                        as u8,
                )
            }
            bytes.push(255)
        }
    }
    std::fs::write(
        if s.night {
            "target/hero.bmp"
        } else {
            "target/light.bmp"
        },
        bytes,
    )
    .unwrap();
}
#[test]
fn snapshots() {
    let mut s = Panel {
        ready: true,
        night: true,
        key: Some(0),
        ..Default::default()
    };
    unsafe { render(null_mut(), &s, true) }
    s.night = false;
    s.category = 2;
    s.text = "bao cao .pdf".into();
    s.items = [
        "Báo cáo tài chính.pdf",
        "Báo cáo tháng 12.pdf",
        "Báo cáo dự án.pdf",
    ]
    .map(|t| Row::link(t, r"D:\Tài liệu\Công việc", 1, ""))
    .to_vec();
    unsafe { render(null_mut(), &s, true) }
}
