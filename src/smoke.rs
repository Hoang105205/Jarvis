//! Isolated Win32 controls. No hotkey registration, clipboard, real file index or focus.
use super::*;
#[test]
fn hidden_window_lookup_shelf_clipboard() {
    unsafe {
        let (h, font) = make_window(&wide("Jarvis.V3.Hidden.Test"), &wide("Fixture")).unwrap();
        assert_eq!(IsWindowVisible(h), 0);
        assert_eq!(
            FindWindowW(
                wide("Jarvis.V3.Hidden.Test").as_ptr(),
                wide("Fixture").as_ptr()
            ),
            h
        );
        assert!(!input(h).is_null());
        app(|p| {
            p.prefs.extra = serde_json::json!({"en":true});
            p.ready = true;
        });
        use windows_sys::Win32::System::Threading::{
            GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources,
        };
        let handles = || {
            [GR_GDIOBJECTS, GR_USEROBJECTS].map(|kind| GetGuiResources(GetCurrentProcess(), kind))
        };
        let mut before = handles();
        for i in 0..220 {
            if i == 20 {
                before = handles();
            }
            switch(h, if i % 2 == 0 { 4 } else { 0 }, true);
            assert_eq!(IsWindowVisible(h), 0);
            assert_eq!(
                app(|p| p.width()),
                if i % 2 == 0 { menu::WIDTH } else { WIDTH }
            );
            let mut r = RECT::default();
            GetClientRect(input(h), &mut r);
            assert_eq!(r.right, if i % 2 == 0 { menu::INPUT } else { 528 });
        }
        eprintln!(
            "200 hidden transitions GDI/USER {before:?} -> {:?}",
            handles()
        );
        SetWindowTextW(input(h), wide("báo cáo").as_ptr());
        assert_eq!(app(|p| p.text.clone()), "báo cáo");
        app(|p| {
            p.items = (0..10)
                .map(|i| {
                    Row::link(
                        &format!("File {i}"),
                        "Demo",
                        1,
                        &format!(r"D:\test\{i}.txt"),
                    )
                })
                .collect();
            p.waiting = false;
        });
        controls::toggle(h, 1, false);
        controls::toggle(h, 3, true);
        controls::stash(h);
        controls::shelf(h);
        assert_eq!(app(|p| p.items.len()), 3);
        app(|p| {
            let row = p.items[2].clone();
            assert_eq!(p.drag_group(row.clone()).len(), 1);
            assert_eq!(p.batch().len(), 3);
            p.sel.all(&p.items);
            for _ in 0..50 {
                assert_eq!(p.drag_group(row.clone()).len(), 3);
            }
            p.sel.clear();
        });
        controls::remove(h, false);
        assert_eq!(app(|p| p.items.len()), 2);
        controls::shelf(h);
        assert_eq!(app(|p| p.text.clone()), "báo cáo");
        switch(h, 4, true);
        controls::filter(h, 1);
        assert_eq!(app(|p| p.filter), 1);
        assert_eq!(app(|p| p.sel.shelf.len()), 2);
        DestroyWindow(h);
        DeleteObject(font);
    }
}
