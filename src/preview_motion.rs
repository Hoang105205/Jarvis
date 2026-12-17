//! Animate only the non-activating preview. Keep the search input stationary.
use super::*;
use std::time::Instant;
const TICK: usize = 71;
struct Motion {
    start: Instant,
    from: f32,
    to: f32,
    x: i32,
    y: i32,
    side: i32,
}
thread_local! {static MOTION:RefCell<Option<Motion>>=const{RefCell::new(None)};}
impl Motion {
    fn value(&self) -> (f32, bool) {
        let duration = if self.to > self.from { 0.145 } else { 0.095 };
        let t = (self.start.elapsed().as_secs_f32() / duration).min(1.);
        (interpolate(self.from, self.to, t), t >= 1.)
    }
}
fn interpolate(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * (1. - (1. - t).powi(3))
}
unsafe fn enabled() -> bool {
    let mut on = 0i32;
    SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut on as *mut i32).cast(),
        0,
    ) != 0
        && on != 0
}
pub unsafe fn stop(h: HWND) {
    KillTimer(h, TICK);
    MOTION.set(None);
    ShowWindow(h, SW_HIDE);
}
pub unsafe fn open(h: HWND, x: i32, y: i32, side: i32) {
    let from = MOTION.with_borrow(|m| m.as_ref().map_or(0., |v| v.value().0));
    let animate = enabled() && from < 1.;
    MOTION.set(Some(Motion {
        start: Instant::now(),
        from: if animate { from } else { 1. },
        to: 1.,
        x,
        y,
        side,
    }));
    if animate && SetTimer(h, TICK, 15, None) == 0 {
        MOTION.with_borrow_mut(|m| m.as_mut().unwrap().from = 1.);
    }
    tick(h);
}
pub unsafe fn dismiss(h: HWND) {
    if !enabled() || IsWindowVisible(h) == 0 {
        return stop(h);
    }
    let closing = MOTION.with_borrow_mut(|m| {
        let Some(v) = m else { return false };
        if v.to != 0. {
            v.from = v.value().0;
            v.to = 0.;
            v.start = Instant::now();
        }
        true
    });
    if !closing || SetTimer(h, TICK, 15, None) == 0 {
        stop(h)
    }
}
pub unsafe fn tick(h: HWND) {
    let Some((value, x, y, side, done, closing)) = MOTION.with_borrow(|m| {
        m.as_ref().map(|v| {
            let (a, end) = v.value();
            (a, v.x, v.y, v.side, end || v.from == v.to, v.to == 0.)
        })
    }) else {
        return;
    };
    if done {
        KillTimer(h, TICK);
        if closing {
            return stop(h);
        }
    }
    let offset = ((1. - value) * 8.).round() as i32;
    if SetLayeredWindowAttributes(h, 0, (255. * value).round() as u8, LWA_ALPHA) == 0 {
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, style & !(WS_EX_LAYERED as isize));
    }
    SetWindowPos(
        h,
        HWND_TOPMOST,
        x - side * offset,
        y,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
}
#[test]
fn easing_has_stable_endpoints() {
    for (a, b) in [(0., 1.), (1., 0.), (0.4, 1.)] {
        assert_eq!(interpolate(a, b, 0.), a);
        assert_eq!(interpolate(a, b, 1.), b);
        assert!((interpolate(a, b, 0.5) - b).abs() < (a - b).abs() * 0.2);
    }
}
#[test]
fn nonactivating_transition_under_a_hidden_parent() {
    unsafe {
        let class = wide("STATIC");
        let parent = CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            200,
            200,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!parent.is_null());
        let child = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_CHILD,
            0,
            0,
            80,
            80,
            parent,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!child.is_null());
        for _ in 0..20 {
            open(child, 10, 10, 1);
            MOTION.with_borrow_mut(|m| {
                m.as_mut().unwrap().start -= std::time::Duration::from_millis(200)
            });
            tick(child);
            let mut alpha = 0;
            assert_ne!(
                GetLayeredWindowAttributes(child, null_mut(), &mut alpha, null_mut()),
                0
            );
            assert_eq!(alpha, 255);
            assert_eq!(IsWindowVisible(child), 0);
            dismiss(child);
            assert_eq!(GetWindowLongPtrW(child, GWL_STYLE) & WS_VISIBLE as isize, 0);
        }
        DestroyWindow(parent);
    }
}
