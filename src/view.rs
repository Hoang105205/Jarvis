use super::*;
mod icons;
pub const TABS: [(i32, i32); 5] = [(18, 85), (112, 119), (240, 75), (324, 110), (443, 121)];
fn bgr(hex: u32) -> u32 {
    (hex.swap_bytes() >> 8) & 0xffffff
}
pub fn edit_colors(night: bool) -> (u32, u32) {
    if night {
        (bgr(0x242529), bgr(0xf6f6f7))
    } else {
        (bgr(0xffffff), bgr(0x1b1c20))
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
impl menu::Surface for Canvas {
    fn fill_rect(&self, r: [i32; 4], radius: i32, color: u32) {
        unsafe { self.box_at(r, 2 * radius, bgr(color)) }
    }
    fn label(&self, r: [i32; 4], text: &str, font: menu::Font, color: u32) {
        let (f, center) = match font {
            menu::Font::Text => (self.small, false),
            menu::Font::Small => (self.caption, false),
            menu::Font::Icon => (self.mini, true),
        };
        unsafe { self.text(r, text, f, bgr(color), center) }
    }
}
impl Canvas {
    unsafe fn new(dc: HDC, dark: bool) -> Self {
        let pair = |day, night| bgr(if dark { night } else { day });
        Self {
            dc,
            small: face(29, 400, false),
            body: face(32, 600, false),
            heading: face(33, 500, false),
            sign: face(43, 400, true),
            tiny: face(22, 700, false),
            caption: face(26, 400, false),
            label: face(29, 600, false),
            mini: face(31, 400, true),
            bright: edit_colors(dark).1,
            muted: pair(0x555861, 0xc1c3c8),
            edge: pair(0xdadce0, 0x45464b),
            panel: pair(0xfafafb, 0x242529),
            active: pair(0xdceaff, 0x28496e),
            accent: pair(0x075dbe, 0x99cbff),
            chip: pair(0xeceef1, 0x36383e),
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
        self.text([x, y, w, 22], label, self.caption, self.muted, true)
    }
    unsafe fn clipboard(&self, s: &Panel) {
        menu::paint(self, s);
        menu::images(self.dc, s);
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
        self.box_at([1, 1, WIDTH - 2, h - 2], 40, self.panel);
        let top = edit_colors(s.night).0;
        self.box_at([1, 1, WIDTH - 2, HEADER - 1], 40, top);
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
                if selected {
                    self.box_at([x + w / 2 - 12, 111, 24, 2], 2, self.accent);
                } else if s.over == Some(Hit::Tab(i)) {
                    self.box_at([x, 82, w, 30], 12, self.chip);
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
            self.key(612, 85, 60, "Tab");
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
            let over = matches!(s.over,Some(Hit::Row(n)|Hit::Toggle(n)|Hit::Preview(n)) if n==i);
            if selected || over {
                self.box_at(
                    [10, y + 1, WIDTH - 20, rh - 2],
                    16,
                    if selected { self.active } else { self.chip },
                )
            }
            if main {
                let glyph = ["\u{e80a}", "\u{e8d5}", "\u{e945}", "\u{e77f}"][i.min(3)];
                let tint = if selected { self.accent } else { self.muted };
                if i == 1 {
                    let top = 2 * (y + rh / 2) - 15;
                    let pen = CreatePen(PS_SOLID, 3, tint);
                    let old = SelectObject(self.dc, pen);
                    let points = [(0, 0), (14, 0), (19, 5), (38, 5), (38, 30), (0, 30), (0, 0)]
                        .map(|(x, y)| POINT {
                            x: 61 + x,
                            y: top + y,
                        });
                    Polyline(self.dc, points.as_ptr(), points.len() as i32);
                    MoveToEx(self.dc, 61, top + 11, null_mut());
                    LineTo(self.dc, 99, top + 11);
                    SelectObject(self.dc, old);
                    DeleteObject(pen);
                } else {
                    self.text([22, y, 36, rh], glyph, self.sign, tint, true);
                }
                self.text(
                    [68, y, 470, rh],
                    &row.title,
                    self.heading,
                    self.bright,
                    false,
                );
                self.text(
                    [585, y, 88, rh],
                    &format!("Ctrl   {}", i + 1),
                    self.caption,
                    self.muted,
                    true,
                );
            } else {
                self.badge(24, y + rh / 2 - 18, row);
                let width = if selected || over || s.sel.selected(row) {
                    490
                } else {
                    582
                };
                self.text(
                    [73, y + 8, width, 23],
                    &row.title,
                    self.body,
                    self.bright,
                    false,
                );
                self.text(
                    [73, y + 31, width, 22],
                    if s.shelf() && s.availability.as_ref().is_some_and(|a| a.missing(row)) {
                        s.tr("Tệp không khả dụng", "File unavailable")
                    } else {
                        &row.detail
                    },
                    self.caption,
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
        let files = s.items.get(s.active).is_some_and(drag::candidate);
        let has_shelf = !s.sel.shelf.is_empty();
        self.text(
            [
                25,
                foot,
                if has_shelf {
                    165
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
            self.text(
                [194, foot, 28, FOOT],
                "\u{e7b8}",
                self.mini,
                self.accent,
                true,
            );
            self.text(
                [216, foot, 78, FOOT],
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
                    s.tr("Thêm vào khay", "Add to shelf"),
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
            self.text(
                [518, foot, 24, FOOT],
                "\u{e74a}",
                self.mini,
                self.muted,
                true,
            );
            self.text(
                [543, foot, 24, FOOT],
                "\u{e74b}",
                self.mini,
                self.muted,
                true,
            );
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
        let font = face(if s.clip() { 32 } else { 52 }, 400, false);
        painter.text(
            if s.clip() {
                [42, 8, menu::INPUT, 34]
            } else {
                [62, 16, 525, 40]
            },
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
        let alpha = if y < if s.clip() {
            menu::TOP as usize
        } else {
            HEADER as usize
        } || !(s.glass || preview)
        {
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
            let fg = if inside(0, h, if s.clip() { 13 } else { 20 }) {
                buf[(y * WIDTH + x) as usize]
            } else {
                0
            };
            let u = i as f32 / w as f32;
            let v = j as f32 / height as f32;
            let n = (u + v) / 2.;
            let bg = if s.night {
                [75. + 24. * n, 67. + 20. * n, 60. + 17. * n]
            } else {
                [212. + 17. * n, 208. + 17. * n, 202. + 17. * n]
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
            if s.night {
                "target/menu-dark.bmp"
            } else if s.prefs.extra["direct"] == true {
                "target/direct.bmp"
            } else {
                "target/clipboard.bmp"
            }
        } else if !s.en() {
            "target/lookup-vi.bmp"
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
    s.night = true;
    s.prefs.extra["en"] = false.into();
    s.items[0].title = "Bản kế hoạch ra mắt sản phẩm và lịch bàn giao quý IV.pdf".into();
    s.items[0].detail = r"D:\Dự án\Bản phê duyệt\Tháng 12".into();
    unsafe { render(null_mut(), &s, true) }
    s.night = false;
    s.prefs.extra["en"] = true.into();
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
        ("Image", ""),
        ("Gửi bản thiết kế trước thứ Sáu nhé.", "Notes"),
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
    let sample = std::fs::read("target/hero.bmp").unwrap();
    s.entries[3].image = Some(std::sync::Arc::new(sample[14..].to_vec()));
    s.entries[3].text.clear();
    s.items = s.entries.iter().map(|i| i.row.clone()).collect();
    for (i, y, rh) in s.menu_rows() {
        assert_eq!(s.hit(120, y + 1), Some(Hit::Row(i)));
        assert_eq!(s.hit(120, y + rh - 1), Some(Hit::Row(i)));
    }
    assert_eq!(s.hit(350, s.height() - 16), Some(Hit::Settings));
    assert_eq!(s.hit(24, s.height() - 16), Some(Hit::Filter));
    s.night = true;
    unsafe { render(null_mut(), &s, true) }
    s.night = false;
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
