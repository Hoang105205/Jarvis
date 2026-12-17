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
            body: font(15., DWRITE_FONT_WEIGHT_NORMAL, false)?,
            small: font(13., DWRITE_FONT_WEIGHT_NORMAL, false)?,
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
        self.target.BindDC(
            DeviceContext(dc),
            &Bounds {
                left: 0,
                top: 0,
                right: menu::WIDTH * 2,
                bottom: height * 2,
            },
        )?;
        self.target.BeginDraw();
        self.target
            .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        menu::paint(self, s);
        self.target.EndDraw(None, None)?;
        menu::images(dc, s);
        Ok(())
    }
}
impl menu::Surface for Renderer {
    fn fill_rect(&self, r: [i32; 4], radius: i32, color: u32) {
        unsafe { self.fill(r.map(|v| v as f32), radius as f32, color) }
    }
    fn label(&self, r: [i32; 4], text: &str, font: menu::Font, color: u32) {
        unsafe {
            self.text(
                r.map(|v| v as f32),
                text,
                match font {
                    menu::Font::Text => &self.body,
                    menu::Font::Small => &self.small,
                    menu::Font::Icon => &self.icon,
                },
                color,
            )
        }
    }
}
