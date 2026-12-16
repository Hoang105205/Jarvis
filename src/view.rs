use super::*;
mod icons;
pub const TABS: [(i32, i32); 5] = [(18, 85), (112, 119), (240, 75), (324, 110), (443, 121)];
fn bgr(hex: u32) -> u32 {
    (hex.swap_bytes() >> 8) & 0xffffff
}
pub fn edit_colors(night: bool) -> (u32, u32) {
    if night {
        (bgr(0x191e2a), bgr(0xf1f6ff))
    } else {
        (bgr(0xffffff), bgr(0x172339))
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
    tiny: HFONT,
    caption: HFONT,
    label: HFONT,
    mini: HFONT,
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
            small: face(29, 400, false),
            body: face(34, 600, false),
            heading: face(35, 600, false),
            sign: face(43, 400, true),
            tiny: face(22, 700, false),
            caption: face(28, 500, false),
            label: face(29, 600, false),
            mini: face(31, 400, true),
            bright: edit_colors(dark).1,
            muted: pair(0x404c62, 0xbfc9d9),
            edge: pair(0xd9dfeb, 0x424c5f),
            panel: pair(0xf9faff, 0x171c27),
            active: pair(0xd2e5ff, 0x2b456c),
            accent: pair(0x114da6, 0xabdaff),
            chip: pair(0xffffff, 0x303954),
        }
    }
    unsafe fn box_at(&self, region: [i32; 4], radius: i32, color: u32) {
        let [x, y, w, h] = region.map(|v| v * 2);
        SetDCBrushColor(self.dc, color);
        RoundRect(self.dc, x, y, x + w + 1, y + h + 1, radius * 2, radius * 2);
    }
    unsafe fn text(&self, region: [i32; 4], t: &str, font: HFONT, color: u32, center: bool) {
        let [x, y, w, h] = region.map(|v| v * 2);
        let mut bounds = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        SetTextColor(self.dc, color);
        SelectObject(self.dc, font);
        let flags = DT_SINGLELINE
            | if t.contains('\\') {
                DT_PATH_ELLIPSIS
            } else {
                DT_END_ELLIPSIS
            }
            | DT_NOPREFIX
            | DT_VCENTER
            | if center { DT_CENTER } else { 0 };
        DrawTextW(self.dc, wide(t).as_ptr(), -1, &mut bounds, flags);
    }
    unsafe fn key(&self, x: i32, y: i32, w: i32, label: &str) {
        self.box_at([x, y, w, 23], 10, self.edge);
        self.box_at([x + 1, y + 1, w - 2, 21], 9, self.chip);
        self.text([x, y, w, 22], label, self.caption, self.muted, true)
    }
    unsafe fn clipboard(&self, s: &Panel) {
        let width = s.width();
        let h = s.height();
        let foot = h - FOOT;
        let dc = self.dc;
        self.box_at([0, 0, width, h], 0, self.edge);
        self.box_at([1, 1, width - 2, h - 2], 42, self.panel);
        self.box_at([1, 1, width - 2, 71], 42, edit_colors(s.night).0);
        self.box_at([1, 36, width - 2, 36], 0, edit_colors(s.night).0);
        self.box_at([1, 72, width - 2, 1], 0, self.edge);
        for (x, hit, icon) in [
            (16, Hit::Home, "\u{e77f}"),
            (370, Hit::Clear, "\u{e711}"),
            (415, Hit::Filter, "\u{e71c}"),
            (465, Hit::Settings, "\u{e713}"),
        ] {
            if hit == Hit::Clear && s.text.is_empty() {
                continue;
            }
            let active = s.over == Some(hit) || (hit == Hit::Filter && s.filter != 0);
            if active {
                self.box_at([x, 17, 38, 38], 20, self.active)
            }
            self.text(
                [x, 16, 38, 40],
                icon,
                if hit == Hit::Clear {
                    self.mini
                } else {
                    self.sign
                },
                if active { self.accent } else { self.muted },
                true,
            )
        }
        if s.items.is_empty() {
            let hint = if s.waiting {
                s.tr("Đang tìm…", "Searching…")
            } else if s.filter > 0 || !s.text.is_empty() {
                s.tr("Không có mục phù hợp", "No matching clips")
            } else if s.config().mode == 0 {
                s.tr(
                    "Lịch sử Windows trống · Cài đặt để chọn chế độ",
                    "No Windows history · Choose a mode in Settings",
                )
            } else {
                s.tr("Sao chép để thêm mục mới", "Copy something to get started")
            };
            self.text([14, 78, width - 28, 53], hint, self.small, self.muted, true);
        }
        for (i, e) in s
            .entries
            .iter()
            .enumerate()
            .skip(s.first())
            .take(s.visible_rows())
        {
            let y = 78 + (i - s.first()) as i32 * 53;
            let active = s.active == i;
            if active || s.over == Some(Hit::Row(i)) || s.over == Some(Hit::Pin(i)) {
                self.box_at(
                    [8, y + 1, width - 16, 51],
                    20,
                    if active { self.active } else { self.chip },
                )
            }
            let (glyph, color) = if e.image.is_some() {
                ("\u{eb9f}", 0x8758ce)
            } else if !e.files.is_empty() {
                ("\u{e8b7}", 0x2469cd)
            } else if e.text.starts_with("http") {
                ("\u{e71b}", 0x187989)
            } else {
                ("\u{e8d2}", 0x127c72)
            };
            self.box_at([20, y + 10, 33, 33], 17, bgr(color));
            self.text([20, y + 10, 33, 33], glyph, self.mini, 0xffffff, true);
            if let Some(d) = &e.image
                && d.len() >= 40
            {
                let w = i32::from_le_bytes(d[4..8].try_into().unwrap());
                let ht = i32::from_le_bytes(d[8..12].try_into().unwrap()).unsigned_abs() as i32;
                let bits = u16::from_le_bytes(d[14..16].try_into().unwrap());
                if (1..=16384).contains(&w)
                    && (1..=16384).contains(&ht)
                    && matches!(bits, 24 | 32)
                    && d[..4] == 40u32.to_le_bytes()
                    && d[16..20] == [0; 4]
                    && d[32..36] == [0; 4]
                    && d.len() >= 40 + ((w as usize * bits as usize).div_ceil(32) * 4) * ht as usize
                {
                    let n = w.min(ht);
                    let mut bmi = BITMAPINFO::default();
                    std::ptr::copy_nonoverlapping(
                        d.as_ptr(),
                        (&mut bmi.bmiHeader as *mut BITMAPINFOHEADER).cast(),
                        40,
                    );
                    StretchDIBits(
                        dc,
                        40,
                        (y + 10) * 2,
                        66,
                        66,
                        (w - n) / 2,
                        (ht - n) / 2,
                        n,
                        n,
                        d[40..].as_ptr().cast(),
                        &bmi,
                        0,
                        SRCCOPY,
                    );
                }
            }
            self.text(
                [66, y + 3, 352, 25],
                &e.row.title,
                self.body,
                self.bright,
                false,
            );
            self.text(
                [66, y + 27, 369, 20],
                &e.row.detail,
                self.caption,
                self.muted,
                false,
            );
            self.text(
                [422, y, 32, 53],
                &(i + 1 - s.first()).to_string(),
                self.caption,
                self.muted,
                true,
            );
            if e.pinned || active || s.over == Some(Hit::Pin(i)) || s.over == Some(Hit::Row(i)) {
                self.text(
                    [457, y, 42, 53],
                    if e.pinned { "\u{e77a}" } else { "\u{e718}" },
                    self.mini,
                    if e.pinned { self.accent } else { self.muted },
                    true,
                )
            }
        }
        self.box_at([1, foot, width - 2, 1], 0, self.edge);
        let filters = if s.en() {
            ["All", "Text", "Images", "Files", "Pinned"]
        } else {
            ["Tất cả", "Chữ", "Ảnh", "Tệp", "Ghim"]
        };
        self.text(
            [20, foot, 230, FOOT],
            &s.status(),
            self.caption,
            self.muted,
            false,
        );
        self.text(
            [252, foot, 60, FOOT],
            s.tr("Chép", "Copy"),
            self.caption,
            self.muted,
            true,
        );
        self.key(314, foot + 12, 46, "Enter");
        self.text(
            [375, foot, 80, FOOT],
            filters[s.filter],
            self.label,
            self.accent,
            true,
        );
        self.key(458, foot + 12, 40, "Tab")
    }
    unsafe fn draw(&self, s: &Panel) {
        if s.clip() {
            self.clipboard(s);
            return;
        }
        let h = s.height();
        let main = s.shortcuts();
        let foot = h - FOOT;
        self.box_at([0, 0, WIDTH, h], 0, self.edge);
        self.box_at([1, 1, WIDTH - 2, h - 2], 42, self.panel);
        let top = edit_colors(s.night).0;
        self.box_at([1, 1, WIDTH - 2, HEADER - 1], 42, top);
        self.box_at([1, HEADER - 23, WIDTH - 2, 23], 0, top);
        self.box_at([1, HEADER, WIDTH - 2, 1], 0, self.edge);
        for (x, hit, icon) in [
            (
                16,
                Hit::Home,
                if s.is_home() { "\u{e721}" } else { "\u{e72b}" },
            ),
            (592, Hit::Clear, "\u{e711}"),
            (638, Hit::Settings, "\u{e713}"),
        ] {
            if hit == Hit::Clear && s.text.is_empty() {
                continue;
            }
            let hover = s.over == Some(hit);
            if hover {
                self.box_at([x, 17, 38, 38], 20, self.active)
            }
            self.text(
                [x, 16, 38, 40],
                icon,
                if hit == Hit::Clear {
                    self.mini
                } else {
                    self.sign
                },
                if hover { self.accent } else { self.muted },
                true,
            )
        }
        if s.shelf() {
            self.text(
                [26, 76, 370, 31],
                s.tr(
                    "Khay tệp   ·   Ctrl + Shift + S",
                    "File Shelf   ·   Ctrl + Shift + S",
                ),
                self.label,
                self.accent,
                false,
            );
            self.text(
                [554, 76, 116, 31],
                s.tr("Dọn khay", "Clear shelf"),
                self.caption,
                self.muted,
                true,
            );
        } else if s.is_home() {
            self.text(
                [26, 79, 300, 30],
                if main {
                    s.tr("Truy cập nhanh", "Quick access")
                } else {
                    s.tr("Gợi ý", "Suggestions")
                },
                self.caption,
                self.muted,
                false,
            );
        } else {
            for (i, &(x, w)) in TABS.iter().enumerate() {
                let selected = i == s.category;
                if selected || s.over == Some(Hit::Tab(i)) {
                    self.box_at(
                        [x, 82, w, 30],
                        16,
                        if selected { self.active } else { self.chip },
                    )
                }
                self.text(
                    [x, 81, w, 31],
                    if s.en() {
                        session::MODES_EN[i]
                    } else {
                        session::MODES[i]
                    },
                    if selected { self.label } else { self.small },
                    if selected { self.accent } else { self.muted },
                    true,
                )
            }
            self.key(625, 85, 44, "Tab");
        }
        let (start, rh) = s.layout();
        if s.items.is_empty() {
            let hint = if s.shelf() {
                s.tr(
                    "Khay trống · Ctrl + S để thêm tệp",
                    "No files here · Add files with Ctrl + S",
                )
            } else if s.waiting {
                s.tr("Đang tìm…", "Searching…")
            } else if !s.ready && s.category == 2 {
                s.tr("Đang tìm trên các ổ đĩa…", "Searching drives…")
            } else {
                s.tr(
                    "Không tìm thấy kết quả. Thử từ khóa khác.",
                    "No results. Try another search.",
                )
            };
            self.text(
                [20, start, WIDTH - 40, foot - start],
                hint,
                self.body,
                self.muted,
                true,
            );
        }
        for (i, row) in s.items.iter().enumerate().skip(s.first()).take(5) {
            let y = start + rh * (i - s.first()) as i32;
            let selected = i == s.active;
            if selected || s.sel.selected(row) || s.over == Some(Hit::Row(i)) {
                self.box_at(
                    [10, y + 1, WIDTH - 20, rh - 2],
                    22,
                    if selected { self.active } else { self.chip },
                )
            }
            self.badge(26, y + rh / 2 - 18, row);
            if main {
                self.text(
                    [77, y, 460, rh],
                    &row.title,
                    self.heading,
                    self.bright,
                    false,
                );
                self.key(599, y + 16, 40, "Ctrl");
                self.key(644, y + 16, 24, &(i + 1).to_string());
            } else {
                let width = if selected || drag::candidate(row) {
                    490
                } else {
                    582
                };
                self.text(
                    [77, y + 7, width, 25],
                    &row.title,
                    self.body,
                    self.bright,
                    false,
                );
                self.text(
                    [77, y + 32, width, 23],
                    if s.shelf() && s.availability.as_ref().is_some_and(|a| a.missing(row)) {
                        s.tr("Tệp không khả dụng", "File unavailable")
                    } else {
                        &row.detail
                    },
                    self.small,
                    self.muted,
                    false,
                );
                if drag::candidate(row) {
                    if selected
                        || s.over == Some(Hit::Row(i))
                        || s.over == Some(Hit::Preview(i))
                        || s.over == Some(Hit::Toggle(i))
                    {
                        self.text([574, y, 48, rh], "\u{e7b3}", self.mini, self.accent, true);
                        self.text([623, y, 46, rh], "\u{e739}", self.mini, self.muted, true);
                    }
                    if s.sel.selected(row) {
                        self.box_at([633, y + 20, 26, 24], 12, self.accent);
                        self.text(
                            [633, y + 20, 26, 24],
                            "\u{e73e}",
                            self.mini,
                            self.panel,
                            true,
                        );
                    }
                } else if selected {
                    let verb = match row.target {
                        Target::Copy(_) => s.tr("Chép", "Copy"),
                        Target::Command(_) => s.tr("Chạy", "Run"),
                        _ => s.tr("Mở", "Open"),
                    };
                    self.text([578, y, 53, rh], verb, self.caption, self.accent, true);
                    self.text([629, y, 36, rh], "\u{e751}", self.mini, self.accent, true)
                }
            }
        }
        if s.items.len() > 5 {
            let track = 5 * rh - 14;
            let thumb = (track * 5 / s.items.len() as i32).max(22);
            let pos = (track - thumb) * s.first() as i32 / (s.items.len() - 5) as i32;
            self.box_at([WIDTH - 7, start + 7 + pos, 3, thumb], 3, self.edge)
        }
        self.box_at([1, foot, WIDTH - 2, 1], 0, self.edge);
        let mark = LoadImageW(
            GetModuleHandleW(null()),
            101usize as _,
            IMAGE_ICON,
            44,
            44,
            LR_SHARED,
        ) as HICON;
        DrawIconEx(
            self.dc,
            44,
            2 * foot + 26,
            mark,
            44,
            44,
            0,
            null_mut(),
            DI_NORMAL,
        );
        let files = s.items.get(s.active).is_some_and(drag::candidate);
        let has_shelf = !s.sel.shelf.is_empty();
        self.text(
            [
                52,
                foot,
                if has_shelf {
                    138
                } else if files {
                    240
                } else {
                    360
                },
                FOOT,
            ],
            &s.status(),
            self.caption,
            self.muted,
            false,
        );
        if has_shelf {
            self.box_at([196, foot + 10, 98, 28], 16, self.active);
            self.text(
                [196, foot + 10, 98, 28],
                &format!("{}  {}", s.tr("Khay", "Shelf"), s.sel.shelf.len()),
                self.label,
                self.accent,
                true,
            );
        }
        if files {
            self.text(
                [300, foot, 98, FOOT],
                if s.shelf() && s.sel.len() == 0 {
                    s.tr("Chép hết", "Copy all")
                } else {
                    s.tr("Sao chép", "Copy")
                },
                self.caption,
                self.accent,
                true,
            );
            if !s.shelf() {
                self.text(
                    [400, foot, 94, FOOT],
                    s.tr("+ Vào khay", "+ Shelf"),
                    self.caption,
                    self.accent,
                    true,
                );
            }
            self.text(
                [500, foot, 118, FOOT],
                s.tr("Mở vị trí", "Show in folder"),
                self.caption,
                self.muted,
                true,
            );
        } else {
            self.text(
                [412, foot, 108, FOOT],
                s.tr("Di chuyển", "Navigate"),
                self.caption,
                self.muted,
                true,
            );
            self.key(526, foot + 12, 30, "↑");
            self.key(561, foot + 12, 30, "↓");
        }
        self.key(628, foot + 12, 41, "Esc");
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            for f in [
                self.small,
                self.body,
                self.heading,
                self.sign,
                self.mini,
                self.tiny,
                self.caption,
                self.label,
            ] {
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
    info.bmiHeader.biWidth = WIDTH * 2;
    info.bmiHeader.biHeight = -h * 2;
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
    if !s.clip() || s.prefs.extra["direct"] != true || !d2::draw(dc, s) {
        painter.draw(s);
    }
    if preview {
        let font = face(52, 400, false);
        painter.text(
            [62, 16, if s.clip() { 302 } else { 525 }, 40],
            if s.text.is_empty() {
                if s.clip() {
                    "Search clipboard"
                } else {
                    s.tr("Tìm kiếm với Jarvis", "Search with Jarvis")
                }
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
    let len = (WIDTH * h) as usize;
    let pixels = std::slice::from_raw_parts_mut(raw.cast::<u32>(), len * 4);
    // Each output pixel consumes a 2x2 block. Write behind the read position.
    for y in 0..h as usize {
        let alpha = if y < HEADER as usize || !(s.glass || preview) {
            255
        } else if s.night {
            218
        } else {
            237
        };
        for x in 0..WIDTH as usize {
            let i = 4 * y * WIDTH as usize + x * 2;
            let j = i + WIDTH as usize * 2;
            let block = [pixels[i], pixels[i + 1], pixels[j], pixels[j + 1]];
            let average = |mask| {
                ((block.iter().map(|v| v & mask).sum::<u32>() + (mask / 255) * 2) >> 2) & mask
            };
            let rgb = average(0xff00ff) | average(0xff00);
            pixels[y * WIDTH as usize + x] = if alpha == 255 {
                rgb | 0xff000000
            } else {
                pixel_tint(rgb, alpha)
            };
        }
    }
    if preview {
        sample(&mut pixels[..len], h, s)
    } else {
        info.bmiHeader.biWidth = WIDTH;
        info.bmiHeader.biHeight = -h;
        SetDIBitsToDevice(
            out,
            0,
            0,
            WIDTH as _,
            h as _,
            0,
            0,
            0,
            h as _,
            raw,
            &info,
            DIB_RGB_COLORS,
        );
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
    let w = s.width() + 88;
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
                let dx = x - x.clamp(r, s.width() - r);
                let dy = y - y.clamp(top + r, bottom - r);
                dx * dx + dy * dy < r * r
            };
            let fg = if inside(0, h, 22) {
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
        if s.clip() {
            if s.prefs.extra["direct"] == true {
                "target/direct.bmp"
            } else {
                "target/clipboard.bmp"
            }
        } else if s.night {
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
    s.prefs.extra = serde_json::json!({"en":true});
    s.items = s.prefs.home();
    unsafe { render(null_mut(), &s, true) }
    s.night = false;
    s.category = 2;
    s.text = "launch".into();
    s.items = [
        ("Launch overview.pdf", "Design"),
        ("Launch budget.xlsx", "Planning"),
        ("Launch notes.docx", "Documents"),
        ("Launch assets.zip", "Exports"),
    ]
    .map(|(title, dir)| {
        Row::link(
            title,
            &format!(r"D:\Studio\{dir}"),
            1,
            &format!(r"D:\Studio\{dir}\{title}"),
        )
    })
    .to_vec();
    for i in [0, 2] {
        s.sel.toggle(&s.items, i);
    }
    s.sel.stash(s.sel.batch(&s.items, 0));
    unsafe { render(null_mut(), &s, true) }
    s.category = 4;
    s.text.clear();
    s.sel.clear();
    s.active = 1;
    s.prefs.extra["mode"] = 2.into();
    s.entries = [
        (
            "https://github.com/Hoang105205/Jarvis",
            "Pinned   ·   Browser",
        ),
        ("The design review starts at 10:00.", "Notes   ·   Just now"),
        ("Launch overview.pdf", "File Explorer   ·   2 min"),
        ("cargo build --release --locked", "Terminal   ·   6 min"),
        (
            "Design review   /   Thursday at 10:00",
            "Calendar   ·   1 hr",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (title, detail))| clips::Item {
        id: i as u64,
        pinned: i == 0,
        text: title.into(),
        image: None,
        files: if i == 2 { vec![title.into()] } else { vec![] },
        row: Row::link(title, detail, 4, ""),
    })
    .collect();
    s.items = s.entries.iter().map(|i| i.row.clone()).collect();
    for direct in [false, true] {
        s.prefs.extra["direct"] = direct.into();
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let bmp = CreateBitmap(WIDTH, MAX_H, 1, 32, null());
            let original = SelectObject(dc, bmp);
            if direct {
                assert!(d2::draw(dc, &s));
            }
            let mut samples = Vec::new();
            for _ in 0..32 {
                let start = Instant::now();
                render(dc, &s, false);
                GdiFlush();
                samples.push(start.elapsed().as_micros());
            }
            samples.sort();
            println!(
                "Clipboard offscreen render direct={direct} median={} p95={}us",
                samples[16], samples[30]
            );
            SelectObject(dc, original);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
        unsafe { render(null_mut(), &s, true) }
    }
}
