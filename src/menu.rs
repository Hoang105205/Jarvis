//! Shared geometry for Clipboard painting, shortcuts, scrolling and pointer hit tests.
use super::*;
pub const WIDTH: i32 = 404;
pub const TOP: i32 = 51;
pub const FOOT: i32 = 41;
pub const ROW: i32 = 33;
pub const PHOTO: i32 = 70;
pub const INPUT: i32 = 322;
pub const LIMIT: i32 = 510;
impl Panel {
    fn menu_row(&self, i: usize) -> i32 {
        if self.entries.get(i).is_some_and(|e| e.image.is_some()) {
            PHOTO
        } else {
            ROW
        }
    }
    pub fn menu_range(&self) -> std::ops::Range<usize> {
        let mut first = self.active.min(self.items.len().saturating_sub(1));
        let mut end = first;
        let mut room = self.clip_limit - TOP - FOOT;
        if self.items.is_empty() {
            return 0..0;
        }
        room -= self.menu_row(first);
        end += 1;
        while first > 0 && end - first < 9 && room >= self.menu_row(first - 1) {
            first -= 1;
            room -= self.menu_row(first);
        }
        while end < self.items.len() && end - first < 9 && room >= self.menu_row(end) {
            room -= self.menu_row(end);
            end += 1;
        }
        first..end
    }
    pub fn menu_rows(&self) -> impl Iterator<Item = (usize, i32, i32)> + '_ {
        self.menu_range().scan(TOP, |y, i| {
            let h = self.menu_row(i);
            let top = *y;
            *y += h;
            Some((i, top, h))
        })
    }
    pub fn menu_height(&self) -> i32 {
        TOP + FOOT
            + if self.items.is_empty() {
                54
            } else {
                self.menu_rows().map(|(_, _, h)| h).sum()
            }
    }
    pub fn menu_hit(&self, x: i32, y: i32) -> Option<Hit> {
        if y < TOP {
            return (x >= 360 && !self.text.is_empty()).then_some(Hit::Clear);
        }
        if y >= self.height() - FOOT + 3 {
            return match x {
                305.. => Some(Hit::Settings),
                10..=156 => Some(Hit::Filter),
                _ => None,
            };
        }
        self.menu_rows()
            .find(|&(_, top, h)| (top..top + h).contains(&y))
            .map(|(i, _, _)| {
                if self.config().mode != 0 && (307..340).contains(&x) {
                    Hit::Pin(i)
                } else {
                    Hit::Row(i)
                }
            })
    }
}
#[derive(Clone, Copy)]
pub enum Font {
    Text,
    Small,
    Icon,
}
pub trait Surface {
    fn fill_rect(&self, r: [i32; 4], radius: i32, color: u32);
    fn label(&self, r: [i32; 4], text: &str, font: Font, color: u32);
}
pub fn paint(c: &impl Surface, s: &Panel) {
    use Font::*;
    let pair = |day, night| if s.night { night } else { day };
    let panel = pair(0xf6f7fa, 0x242529);
    let edge = pair(0xd2d4da, 0x484a52);
    let fg = pair(0x16191f, 0xf5f6fa);
    let muted = pair(0x60646e, 0xb9bdc8);
    let blue = pair(0x0866d2, 0x1265ca);
    let hover = pair(0xe4e7ec, 0x393c44);
    let accent = pair(0x065abb, 0x8fc6ff);
    let h = s.height();
    c.fill_rect([0, 0, WIDTH, h], 0, edge);
    c.fill_rect([1, 1, WIDTH - 2, h - 2], 12, panel);
    c.fill_rect([9, 8, WIDTH - 18, 34], 8, edge);
    c.fill_rect([10, 9, WIDTH - 20, 32], 7, pair(0xffffff, 0x242529));
    c.label([14, 8, 26, 34], "\u{e721}", Icon, muted);
    if !s.text.is_empty() {
        c.label([363, 8, 28, 34], "\u{e711}", Icon, muted);
    }
    if s.items.is_empty() {
        c.label([18, TOP, WIDTH - 36, 54], s.clip_hint(), Small, muted);
    }
    let first = s.first();
    let history = s.config().mode == 0;
    for (i, y, rh) in s.menu_rows() {
        let Some(e) = s.entries.get(i) else { continue };
        let selected = s.active == i;
        let over = matches!(s.over,Some(Hit::Row(n)|Hit::Pin(n)) if n==i);
        let ink = if selected { 0xffffff } else { fg };
        let secondary = if selected { 0xeaf4ff } else { muted };
        if selected || over {
            c.fill_rect(
                [6, y, WIDTH - 12, rh],
                7,
                if selected { blue } else { hover },
            );
        }
        let pin = !history && (e.pinned || over);
        if e.image.is_none() {
            let mut x = 18;
            if !e.files.is_empty() {
                c.label(
                    [12, y, 25, rh],
                    "\u{e8a5}",
                    Icon,
                    if selected { ink } else { accent },
                );
                x = 41;
            }
            let title = if e.text.is_empty() {
                e.row.title.trim_start_matches("★ ").to_owned()
            } else {
                e.text
                    .chars()
                    .take(500)
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            c.label(
                [x, y, (if pin { 304 } else { 336 }) - x, rh],
                &title,
                Text,
                ink,
            );
        }
        if pin {
            c.label(
                [307, y, 33, rh],
                if e.pinned && s.over == Some(Hit::Pin(i)) {
                    "\u{e77a}"
                } else {
                    "\u{e718}"
                },
                Icon,
                if e.pinned && !selected {
                    accent
                } else {
                    secondary
                },
            );
        }
        c.label(
            [346, y, 48, rh],
            &format!("Ctrl  {}", i - first + 1),
            Small,
            secondary,
        );
    }
    let foot = h - FOOT + 4;
    c.fill_rect([14, foot, WIDTH - 28, 1], 0, edge);
    let button = |x, w, hit| {
        if s.over == Some(hit) {
            c.fill_rect([x, foot + 4, w, 29], 6, hover)
        }
    };
    button(7, 145, Hit::Filter);
    button(305, 92, Hit::Settings);
    let filter = [
        s.tr("Tất cả", "All"),
        s.tr("Văn bản", "Text"),
        s.tr("Ảnh", "Images"),
        s.tr("Tệp", "Files"),
        s.tr("Đã ghim", "Pinned"),
    ][s.filter];
    let color = if s.filter == 0 { muted } else { accent };
    c.label([12, foot, 24, 37], "\u{e71c}", Icon, color);
    c.label(
        [40, foot, 110, 37],
        &format!("{filter}   {}", s.items.len()),
        Small,
        color,
    );
    if !s.notice.is_empty() && !s.items.is_empty() {
        c.label([150, foot, 154, 37], &s.notice, Small, muted);
    } else if s.config().paused && !history {
        c.label(
            [160, foot, 138, 37],
            s.tr("Tạm dừng", "Paused"),
            Small,
            muted,
        );
    }
    c.label(
        [315, foot, 76, 37],
        s.tr("Cài đặt…", "Settings…"),
        Small,
        fg,
    );
}
pub unsafe fn images(dc: HDC, s: &Panel) {
    for (i, y, _) in s.menu_rows() {
        if let Some(d) = s.entries.get(i).and_then(|e| e.image.as_ref()) {
            thumbnail(dc, d, 2 * (y + 5));
        }
    }
}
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
    let scale = (552.0 / w as f64).min(120.0 / h as f64).min(2.0);
    let tw = ((w as f64 * scale).round() as usize).max(1);
    let th = ((h as f64 * scale).round() as usize).max(1);
    let mut pixels = vec![0u8; tw * th * 4];
    for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let col = (i % tw) * w / tw;
        let row = (i / tw) * h / th;
        let offset =
            40 + if field(8) > 0 { h - 1 - row } else { row } * stride + col * (bits as usize / 8);
        pixel[..3].copy_from_slice(&data[offset..offset + 3]);
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = 40;
    info.bmiHeader.biWidth = tw as i32;
    info.bmiHeader.biHeight = -(th as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let checkpoint = SaveDC(dc);
    let top = y + (120 - th as i32) / 2;
    let clip = CreateRoundRectRgn(36, top, 37 + tw as i32, top + th as i32 + 1, 16, 16);
    if !clip.is_null() {
        SelectClipRgn(dc, clip);
        DeleteObject(clip);
    }
    SetDIBitsToDevice(
        dc,
        36,
        y + (120 - th as i32) / 2,
        tw as u32,
        th as u32,
        0,
        0,
        0,
        th as u32,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
    RestoreDC(dc, checkpoint);
}
#[test]
fn mixed_menu_scroll_and_digit_targets() {
    let mut p = Panel {
        category: 4,
        items: Vec::new(),
        ..Default::default()
    };
    for n in 0..25 {
        let row = Row::link("Sample", "", 4, "");
        p.items.push(row.clone());
        p.entries.push(clips::Item {
            id: n,
            row,
            pinned: false,
            text: "Demo".into(),
            files: vec![],
            image: (n % 3 == 0).then(|| std::sync::Arc::new(Vec::new())),
        });
    }
    for limit in [TOP + FOOT + PHOTO, 250, LIMIT] {
        p.clip_limit = limit;
        for _ in 0..25 {
            let range = p.menu_range();
            assert!(range.contains(&p.active));
            assert!(p.height() <= limit);
            assert!(range.len() <= 9);
            for (digit, (i, y, h)) in p.menu_rows().enumerate() {
                assert_eq!(p.first() + digit, i);
                assert_eq!(p.hit(130, y + h / 2), Some(Hit::Row(i)));
                assert_eq!(p.hit(320, y + h / 2), Some(Hit::Row(i)));
            }
            p.scroll(-120);
        }
        p.active = 0;
    }
}
