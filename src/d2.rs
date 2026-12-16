//! Optional Direct2D + DirectWrite clipboard renderer. Coordinates in logical pixels.
use super::*;
use windows::{
    Win32::{
        Foundation::RECT as Bounds,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC as DeviceContext,
        },
    },
    core::{Result, w},
};
thread_local! {static UI_D2: RefCell<Option<Renderer>>=const{RefCell::new(None)};}
pub unsafe fn draw(dc: HDC, s: &Panel) -> bool {
    UI_D2.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = Renderer::create().ok();
        }
        let ok = slot.as_ref().is_some_and(|r| r.paint(dc, s).is_ok());
        if !ok {
            *slot = None;
        }
        ok
    })
}
fn color(hex: u32) -> D2D1_COLOR_F {
    let channel = |s: u32| ((hex >> s) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.,
    }
}
fn rect([left, top, w, h]: [f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}
struct Renderer {
    target: ID2D1DCRenderTarget,
    ink: ID2D1SolidColorBrush,
    body: IDWriteTextFormat,
    small: IDWriteTextFormat,
    sign: IDWriteTextFormat,
    icon: IDWriteTextFormat,
}
impl Renderer {
    unsafe fn create() -> Result<Self> {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 192.,
            dpiY: 192.,
            ..Default::default()
        })?;
        let ink = target.CreateSolidColorBrush(&color(0), None)?;
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let font = |size, weight, icon: bool| -> Result<IDWriteTextFormat> {
            let f = write.CreateTextFormat(
                if icon {
                    w!("Segoe MDL2 Assets")
                } else {
                    w!("Segoe UI")
                },
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-us"),
            )?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if icon {
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            } else {
                let ellipsis = write.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &ellipsis,
                )?;
            }
            Ok(f)
        };
        Ok(Self {
            target,
            ink,
            body: font(16., DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?,
            small: font(13., DWRITE_FONT_WEIGHT_NORMAL, false)?,
            sign: font(20., DWRITE_FONT_WEIGHT_NORMAL, true)?,
            icon: font(16., DWRITE_FONT_WEIGHT_NORMAL, true)?,
        })
    }
    unsafe fn fill(&self, region: [f32; 4], radius: f32, c: u32) {
        self.ink.SetColor(&color(c));
        self.target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: rect(region),
                radiusX: radius,
                radiusY: radius,
            },
            &self.ink,
        );
    }
    unsafe fn text(&self, region: [f32; 4], t: &str, font: &IDWriteTextFormat, c: u32) {
        self.ink.SetColor(&color(c));
        self.target.DrawText(
            &t.encode_utf16().collect::<Vec<_>>(),
            font,
            &rect(region),
            &self.ink,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
    unsafe fn paint(&self, dc: HDC, s: &Panel) -> Result<()> {
        let height = s.height();
        let h = height as f32;
        let foot = h - 48.;
        let pair = |day, night| if s.night { night } else { day };
        let (edge, panel, top, active, hover, fg, muted, accent) = (
            pair(0xd9dfeb, 0x424c5f),
            pair(0xf9faff, 0x171c27),
            pair(0xffffff, 0x191e2a),
            pair(0xd2e5ff, 0x2b456c),
            pair(0xffffff, 0x303954),
            pair(0x172339, 0xf1f6ff),
            pair(0x404c62, 0xbfc9d9),
            pair(0x114da6, 0xabdaff),
        );
        self.target.BindDC(
            DeviceContext(dc),
            &Bounds {
                left: 0,
                top: 0,
                right: 1040,
                bottom: height * 2,
            },
        )?;
        self.target.BeginDraw();
        self.target
            .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        self.target.Clear(Some(&color(edge)));
        self.fill([1., 1., 518., h - 2.], 21., panel);
        self.fill([1., 1., 518., 71.], 21., top);
        self.fill([1., 42., 518., 30.], 0., top);
        self.fill([1., 72., 518., 1.], 0., edge);
        self.text([15., 16., 40., 40.], "\u{e8c8}", &self.sign, muted);
        for (x, hit, glyph) in [
            (390., Hit::Clear, "\u{e711}"),
            (435., Hit::Filter, "\u{e71c}"),
            (485., Hit::Settings, "\u{e713}"),
        ] {
            if hit == Hit::Clear && s.text.is_empty() {
                continue;
            }
            let on = s.over == Some(hit) || (hit == Hit::Filter && s.filter != 0);
            if on {
                self.fill([x - 18., 18., 36., 36.], 10., active);
            }
            self.text(
                [x - 19., 17., 38., 38.],
                glyph,
                if hit == Hit::Settings {
                    &self.sign
                } else {
                    &self.icon
                },
                if on { accent } else { muted },
            );
        }
        if s.items.is_empty() {
            self.text(
                [23., 79., 474., 53.],
                if s.waiting {
                    s.tr("Đang tìm…", "Searching…")
                } else if s.filter > 0 || !s.text.is_empty() {
                    s.tr("Không có mục phù hợp", "No matching clips")
                } else if s.config().mode == 0 {
                    s.tr(
                        "Lịch sử Windows trống · Chọn chế độ trong cài đặt",
                        "No Windows history · Choose a mode in Settings",
                    )
                } else {
                    s.tr("Sao chép để thêm mục mới", "Copy something to get started")
                },
                &self.body,
                muted,
            );
        }
        for (i, r) in s
            .items
            .iter()
            .enumerate()
            .skip(s.first())
            .take(s.visible_rows())
        {
            let y = 78. + 53. * (i - s.first()) as f32;
            let entry = s.entries.get(i);
            let is_image = entry.is_some_and(|e| e.image.is_some());
            let is_file = entry.is_some_and(|e| !e.files.is_empty());
            let pinned = entry.is_some_and(|e| e.pinned);
            let selected = i == s.active;
            let over = s.over == Some(Hit::Row(i)) || s.over == Some(Hit::Pin(i));
            if selected || over {
                self.fill(
                    [10., y + 1., 500., 51.],
                    11.,
                    if selected { active } else { hover },
                );
            }
            let (base, glyph) = if is_file {
                (0x2581cb, "\u{e8b7}")
            } else if is_image {
                (0x8652d6, "\u{eb9f}")
            } else {
                (0x098479, "\u{e8d2}")
            };
            self.fill([24., y + 10., 33., 33.], 9., base);
            self.text([24., y + 10., 33., 33.], glyph, &self.icon, 0xffffff);
            self.text([70., y + 5., 350., 23.], &r.title, &self.body, fg);
            self.text([70., y + 28., 350., 19.], &r.detail, &self.small, muted);
            self.text(
                [430., y, 27., 53.],
                &(i + 1 - s.first()).to_string(),
                &self.small,
                muted,
            );
            if pinned || selected || over {
                self.text(
                    [456., y + 7., 42., 39.],
                    if pinned { "\u{e77a}" } else { "\u{e718}" },
                    &self.icon,
                    if pinned || s.over == Some(Hit::Pin(i)) {
                        accent
                    } else {
                        muted
                    },
                );
            }
        }
        self.fill([1., foot, 518., 1.], 0., edge);
        let filter = [
            s.tr("Tất cả", "All"),
            s.tr("Chữ", "Text"),
            s.tr("Ảnh", "Images"),
            s.tr("Tệp", "Files"),
            s.tr("Ghim", "Pinned"),
        ]
        .get(s.filter)
        .copied()
        .unwrap_or("");
        self.text([22., foot, 230., 48.], &s.status(), &self.small, muted);
        self.text(
            [268., foot, 47., 48.],
            s.tr("Chép", "Copy"),
            &self.small,
            muted,
        );
        self.text([381., foot, 73., 48.], filter, &self.small, accent);
        for (x, key) in [(314., "Enter"), (458., "Tab")] {
            self.fill([x, foot + 12., 44., 23.], 5., edge);
            self.fill([x + 1., foot + 13., 42., 21.], 4., hover);
            self.text([x + 7., foot + 11., 36., 25.], key, &self.small, muted);
        }
        self.target.EndDraw(None, None)?;
        for (i, e) in s
            .entries
            .iter()
            .skip(s.first())
            .take(s.visible_rows())
            .enumerate()
        {
            if let Some(bytes) = &e.image {
                thumbnail(dc, bytes, 2 * (88 + 53 * i as i32));
            }
        }
        Ok(())
    }
}

// Use a fixed amount of sampling work per icon, including large screenshots.
unsafe fn thumbnail(dc: HDC, data: &[u8], y: i32) {
    if data.len() < 40 {
        return;
    }
    let field = |i: usize| i32::from_le_bytes(data[i..i + 4].try_into().unwrap());
    let width = field(4);
    let height = field(8).unsigned_abs() as i32;
    let bits = u16::from_le_bytes([data[14], data[15]]);
    if !(1..=16384).contains(&width)
        || !(1..=16384).contains(&height)
        || !matches!(bits, 24 | 32)
        || field(0) != 40
        || field(16) != 0
        || field(32) != 0
    {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    let stride = (w * bits as usize).div_ceil(32) * 4;
    if data.len() < 40 + h * stride {
        return;
    }
    let side = w.min(h);
    let mut pixels = [0u8; 66 * 66 * 4];
    for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let col = (w - side) / 2 + (i % 66) * side / 66;
        let row = (h - side) / 2 + (i / 66) * side / 66;
        let offset =
            40 + if field(8) > 0 { h - 1 - row } else { row } * stride + col * (bits as usize / 8);
        pixel[..3].copy_from_slice(&data[offset..offset + 3]);
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = 40;
    info.bmiHeader.biWidth = 66;
    info.bmiHeader.biHeight = -66;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    SetDIBitsToDevice(
        dc,
        48,
        y,
        66,
        66,
        0,
        0,
        0,
        66,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
}
