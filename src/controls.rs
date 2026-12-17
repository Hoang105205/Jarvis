use super::*;
pub const CLIP_KEYS: [&str; 3] = ["Alt + C", "Ctrl + Alt + C", "Alt + V"];
pub unsafe fn place(h: HWND, clip: bool) {
    let mut pt = POINT::default();
    let mut located = GetCursorPos(&mut pt) != 0;
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as _,
        ..Default::default()
    };
    if clip
        && GetGUIThreadInfo(0, &mut info) != 0
        && !info.hwndCaret.is_null()
        && info.hwndCaret != input(h)
    {
        let mut caret = POINT {
            x: info.rcCaret.left,
            y: info.rcCaret.bottom,
        };
        if ClientToScreen(info.hwndCaret, &mut caret) != 0 {
            located = true;
            pt = caret
        }
    }
    let mut mon = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mon) == 0 {
        return;
    }
    let r = mon.rcWork;
    let (x, y, height) = if clip {
        let above = pt.y - r.top - 26;
        let below = r.bottom - pt.y - 10;
        let space = if located {
            above.max(below)
        } else {
            r.bottom - r.top
        };
        let ht = space.clamp(menu::TOP + menu::FOOT + menu::PHOTO, menu::LIMIT);
        app(|p| p.clip_limit = ht);
        if located {
            (
                pt.x - 30,
                if below >= ht {
                    pt.y + 10
                } else {
                    pt.y - ht - 26
                },
                ht,
            )
        } else {
            (
                r.left + (r.right - r.left - menu::WIDTH) / 2,
                r.top + (r.bottom - r.top - ht) / 2,
                ht,
            )
        }
    } else {
        (
            r.left + (r.right - r.left - WIDTH) / 2,
            r.top + (r.bottom - r.top - 504) / 3,
            504,
        )
    };
    let width = if clip { menu::WIDTH } else { WIDTH };
    SetWindowPos(
        h,
        HWND_TOPMOST,
        x.clamp(r.left, r.left.max(r.right - width)),
        y.clamp(r.top, r.top.max(r.bottom - height)),
        width,
        height,
        SWP_NOACTIVATE,
    );
}
pub unsafe fn present(h: HWND) {
    launch(h, false)
}
pub unsafe fn launch(h: HWND, clip: bool) {
    if app(|p| p.modal) {
        return;
    }
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
        let focus = clips::Focus::capture();
        app(|p| p.focus = Some(focus));
    }
    switch(h, if clip { 4 } else { 0 }, true);
    place(h, clip);
    let mut cursor = POINT::default();
    if GetCursorPos(&mut cursor) != 0 {
        app(|p| p.hover_start = Some((cursor.x, cursor.y)));
    }
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
    SetFocus(input(h));
    redraw(h);
}
pub unsafe fn hide_preview(h: HWND) {
    KillTimer(h, 3);
    KillTimer(h, 2);
    app(|p| p.hover_preview = false);
    preview::hide();
}
pub unsafe fn close_preview(h: HWND) {
    KillTimer(h, 2);
    KillTimer(h, 3);
    app(|p| p.hover_preview = false);
    preview::fade();
}
pub unsafe fn sync_header(h: HWND) {
    let (clip, hint) = app(|p| {
        (
            p.clip(),
            if p.clip() {
                p.tr("Tìm trong clipboard", "Search clipboard")
            } else if p.shelf() {
                p.tr("Tìm trong khay", "Search shelf")
            } else {
                p.tr("Tìm kiếm với Jarvis", "Search with Jarvis")
            },
        )
    });
    let e = input(h);
    let font = app(|p| if clip { p.clip_font } else { p.lookup_font });
    SendMessageW(e, WM_SETFONT, font as usize, 0);
    if clip {
        MoveWindow(e, 42, 14, menu::INPUT, 22, 1);
    } else {
        MoveWindow(e, 60, 20, 528, 34, 1);
    }
    SendMessageW(e, 0x1501, 1, wide(hint).as_ptr() as isize);
}
pub unsafe fn switch(h: HWND, category: usize, clear: bool) {
    hide_preview(h);
    let changed = app(|p| {
        let changed = p.clip() != (category == 4);
        if p.clip()
            && changed
            && let Some(c) = &mut p.clips
        {
            c.close()
        }
        if changed || clear {
            p.filter = 0
        }
        p.category = category;
        if changed {
            p.last_h = 0;
        }
        if clear || changed {
            p.text.clear()
        }
        changed
    });
    if changed && IsWindowVisible(h) != 0 {
        place(h, category == 4);
    }
    sync_header(h);
    if clear || changed {
        SetWindowTextW(input(h), wide("").as_ptr());
    }
    app(|p| p.query(category == 4));
    if IsWindowVisible(h) != 0 {
        SetFocus(input(h));
    }
    redraw(h);
}
pub unsafe fn dismiss(h: HWND) {
    hide_preview(h);
    if IsWindowVisible(h) != 0 {
        ShowWindow(
            h,
            if app(|p| p.in_tray || p.key.is_some()) {
                SW_HIDE
            } else {
                SW_MINIMIZE
            },
        );
    }
    app(|p| p.focus = None);
    switch(h, 0, true)
}
pub unsafe fn clip_copy(h: HWND, paste: bool, plain: bool) {
    app(|p| {
        if p.require_choice {
            p.notice = p.tr("Chọn lại một mục", "Select an item first").into();
            return;
        }
        if let Some(item) = p.entries.get(p.active)
            && let Some(c) = &mut p.clips
        {
            c.copy(item.id, plain, if paste { p.focus } else { None });
        }
    });
    redraw(h)
}
pub unsafe fn events(h: HWND) {
    let events = app(|p| {
        p.clips
            .as_ref()
            .map(|c| c.events.try_iter().collect::<Vec<_>>())
            .unwrap_or_default()
    });
    for event in events {
        match event {
            clips::Event::Rows(id, entries, status) => {
                if app(|p| p.clip() && p.query_id == id) {
                    hide_preview(h)
                }
                app(|p| {
                    if !p.clip() || p.query_id != id {
                        return;
                    }
                    let current = if p.list {
                        p.entries.get(p.active).map(|i| i.id)
                    } else {
                        None
                    };
                    p.pressed = None;
                    p.require_choice |=
                        current.is_some_and(|id| !entries.iter().any(|e| e.id == id));
                    p.active = current
                        .and_then(|v| entries.iter().position(|i| i.id == v))
                        .unwrap_or(0);
                    p.items = entries.iter().map(|i| i.row.clone()).collect();
                    p.entries = entries;
                    p.notice = status;
                    p.waiting = false;
                    p.over = None;
                })
            }
            clips::Event::Copied(ticket, focus) => {
                if app(|p| p.clip() && p.query_id == ticket) && IsWindowVisible(h) != 0 {
                    dismiss(h);
                    if let Some(f) = focus {
                        f.finish(h);
                    }
                }
            }
            clips::Event::Notice(s) => {
                if app(|p| !p.clip() || p.modal) {
                    desktop::notify(h, &s)
                } else {
                    app(|p| {
                        p.notice = s;
                        p.waiting = false;
                    })
                }
            }
        }
    }
    redraw(h)
}
pub unsafe fn filter(h: HWND, step: usize) {
    hide_preview(h);
    app(|p| {
        p.filter = (p.filter + step) % 5;
        p.query(false);
    });
    redraw(h)
}
pub unsafe fn pin(h: HWND, i: usize, del: bool) {
    hide_preview(h);
    app(|p| {
        if let Some(it) = p.entries.get(i)
            && let Some(c) = &mut p.clips
        {
            if del { c.delete(it.id) } else { c.pin(it.id) }
        }
    });
    redraw(h)
}
pub unsafe fn copy(h: HWND, paths: bool) {
    let rows = app(|p| p.batch());
    if !rows.is_empty() {
        drag::copy(h, rows, paths)
    }
}
pub unsafe fn stash(h: HWND) {
    app(|p| {
        if p.shelf() || p.clip() {
            return;
        }
        let batch = p.batch();
        let total = batch.len();
        let count = p.sel.stash(batch);
        p.notice = if count < total && count > 0 {
            format!("{} {count}/{total}", p.tr("Đã thêm", "Added"))
        } else if count == 0 {
            p.tr("Đã có hoặc khay đầy", "Already added or full").into()
        } else {
            format!("{} +{count}", p.tr("Đã thêm", "Added"))
        };
        p.sel.clear();
    });
    redraw(h)
}
pub unsafe fn shelf(h: HWND) {
    if app(|p| p.shelf()) {
        let (mode, q) = app(|p| (p.home_mode, std::mem::take(&mut p.home_query)));
        switch(h, mode, true);
        SetWindowTextW(input(h), wide(&q).as_ptr());
    } else if !app(|p| p.clip()) {
        app(|p| {
            p.home_query = p.text.clone();
            p.home_mode = p.category;
        });
        switch(h, 5, true)
    }
}
pub unsafe fn remove(h: HWND, all: bool) {
    hide_preview(h);
    app(|p| {
        if !p.shelf() {
            return;
        }
        if all {
            p.sel.shelf.clear()
        } else {
            let rows = p.sel.batch(&p.items, p.active);
            p.sel.remove(rows)
        }
        p.query(false);
    });
    redraw(h)
}
pub unsafe fn show_preview(h: HWND, i: usize, hover: bool) {
    use preview::Source;
    let Some((src, night, en)) = app(|p| {
        let src = if p.clip() {
            let it = p.entries.get(i)?;
            if let Some(img) = &it.image {
                Source::Image(img.clone())
            } else if it.files.len() == 1 {
                Source::File(it.files[0].clone())
            } else if !it.files.is_empty() {
                Source::Files(it.files.clone())
            } else {
                Source::Text(it.text.clone())
            }
        } else {
            let row = p.items.get(i)?;
            match &row.target {
                Target::Open(path) if drag::candidate(row) => Source::File(path.clone()),
                _ => return None,
            }
        };
        p.hover_preview = hover;
        Some((src, p.night, p.en()))
    }) else {
        hide_preview(h);
        return;
    };
    preview::show(h, src, night, en, hover);
    if !preview::visible() {
        app(|p| p.hover_preview = false);
    }
}
pub unsafe fn click_row(h: HWND, i: usize) {
    let ctrl = down(VK_CONTROL);
    let shift = down(VK_SHIFT);
    if app(|p| p.clip()) {
        app(|p| {
            p.active = i;
            p.require_choice = false;
        });
        clip_copy(h, false, false);
        return;
    }
    if ctrl || shift {
        toggle(h, i, shift)
    } else {
        app(|p| {
            p.sel.clear();
            p.active = i;
        });
        use_item(h)
    }
}
pub unsafe fn toggle(h: HWND, i: usize, range: bool) {
    app(|p| {
        if range {
            p.sel.range(&p.items, p.active, i)
        } else {
            p.sel.toggle(&p.items, i)
        }
        p.active = i;
        p.list = true;
        p.notice.clear();
    });
    redraw(h)
}
unsafe fn down(key: u16) -> bool {
    GetKeyState(key as i32) < 0
}
pub unsafe fn navigate(h: HWND, step: isize, shift: bool) {
    let i = app(|p| {
        p.require_choice = false;
        let old = p.active;
        if step.abs() == 1 && !shift {
            p.select(step)
        } else {
            p.active = p
                .active
                .saturating_add_signed(step)
                .min(p.items.len().saturating_sub(1));
        }
        if shift && !p.clip() {
            p.sel.range(&p.items, old, p.active);
        }
        p.list = true;
        p.over = None;
        p.notice.clear();
        p.active
    });
    KillTimer(h, 2);
    KillTimer(h, 3);
    if preview::visible() {
        show_preview(h, i, false)
    }
    redraw(h)
}

pub unsafe fn keyboard(h: HWND, key: u16) -> bool {
    let ctrl = down(VK_CONTROL);
    let shift = down(VK_SHIFT);
    let alt = down(VK_MENU);
    let (clip, shelf_open, list, active) = app(|p| (p.clip(), p.shelf(), p.list, p.active));
    if alt {
        match key {
            VK_P => {
                if preview::visible() {
                    close_preview(h)
                } else {
                    show_preview(h, active, false)
                }
            }
            VK_RETURN if clip => clip_copy(h, true, shift),
            VK_DELETE if clip && list => pin(h, active, true),
            _ => return false,
        }
        return true;
    }
    if ctrl {
        match key {
            VK_OEM_COMMA => desktop::settings(h),
            VK_P if clip => pin(h, active, false),
            49..=57 if clip => {
                if app(|p| {
                    let n = (key - 49) as usize;
                    let idx = p.first() + n;
                    if idx >= p.entries.len() || n >= p.visible_rows() {
                        return false;
                    }
                    p.require_choice = false;
                    p.active = idx;
                    true
                }) {
                    clip_copy(h, false, false)
                }
            }
            48..=52 => switch(h, (key - 48) as usize, true),
            VK_A if list && !clip => {
                app(|p| p.sel.all(&p.items));
                redraw(h)
            }
            VK_A => {
                SendMessageW(input(h), 0xb1, 0, -1);
                app(|p| p.list = false);
            }
            VK_C if !clip => {
                let sel = SendMessageW(input(h), 0xb0, 0, 0) as u32;
                if !shift && sel >> 16 != sel & 0xffff {
                    return false;
                }
                copy(h, shift);
            }
            VK_RETURN if !clip => reveal_selected(h),
            VK_S if !clip => {
                if shift {
                    shelf(h)
                } else {
                    stash(h)
                }
            }
            VK_SPACE if !clip && list => toggle(h, active, false),
            _ => return false,
        }
        return true;
    }
    match key {
        VK_ESCAPE => {
            if preview::visible() {
                close_preview(h)
            } else if app(|p| p.sel.len() > 0) {
                app(|p| p.sel.clear());
                redraw(h)
            } else if shelf_open {
                shelf(h)
            } else {
                dismiss(h)
            }
        }
        VK_RETURN => use_item(h),
        VK_DELETE if shelf_open && list => remove(h, false),
        VK_SPACE if list => {
            if preview::visible() {
                close_preview(h)
            } else {
                show_preview(h, active, false)
            }
        }
        VK_PRIOR | VK_NEXT if preview::visible() => {
            preview::step(if key == VK_PRIOR { -1 } else { 1 })
        }
        VK_UP | VK_DOWN | VK_NEXT | VK_PRIOR => {
            let step = if key == VK_UP || key == VK_PRIOR {
                -1
            } else {
                1
            };
            navigate(
                h,
                step * if key == VK_NEXT || key == VK_PRIOR {
                    app(|p| p.visible_rows()) as isize
                } else {
                    1
                },
                shift,
            );
        }
        VK_TAB if clip => filter(h, if shift { 4 } else { 1 }),
        VK_TAB if shelf_open => shelf(h),
        VK_TAB => switch(
            h,
            app(|p| (p.category + if shift { 3 } else { 1 }) % 4),
            false,
        ),
        VK_F5 => {
            app(|p| {
                if !p.clip()
                    && let Some(s) = &p.engine
                {
                    (s.refresh)()
                }
                p.query(true)
            });
            redraw(h)
        }
        _ => {
            if matches!(
                key,
                VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_BACK | VK_DELETE
            ) {
                app(|p| p.list = false)
            }
            return false;
        }
    }
    true
}
