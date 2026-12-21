use std::{
    cell::{Cell, RefCell},
    ptr::null_mut,
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

#[derive(Copy, Clone)]
struct Layout {
    n: i32,
    d: i32,
    x: i32,
    y: i32,
}
fn scaled(v: i32, n: i32, d: i32) -> i32 {
    ((v as i64 * n as i64 + (v.signum() * d / 2) as i64) / d as i64) as i32
}
impl Layout {
    fn fit(w: i32, h: i32, dpi: u32) -> Self {
        // Physical UI density is bounded by display DPI. Larger clients
        // expand the workspace instead of magnifying every control.
        let cap = (dpi as i32).clamp(96, 144);
        let (n, d) = if w * 96 >= 1000 * cap && h * 96 >= 648 * cap {
            (cap, 96)
        } else if w * 648 < h * 1000 {
            (w, 1000)
        } else {
            (h, 648)
        };
        Self {
            n,
            d,
            x: (w - scaled(1000, n, d)) / 2,
            y: (h - scaled(648, n, d)) / 2,
        }
    }
    fn px(self, v: i32) -> i32 {
        scaled(v, self.n, self.d)
    }
    fn units(self, v: i32) -> i32 {
        scaled(v, self.d, self.n)
    }
}
thread_local! {
    static EXTRA:Cell<(i32,i32)>=const{Cell::new((0,0))};
    static LAYOUT:Cell<Layout>=const{Cell::new(Layout{n:1,d:1,x:0,y:0})};
    static CHILDREN:RefCell<Vec<(HWND,i32,RECT)>>=const{RefCell::new(Vec::new())};
    static FONT:Cell<HFONT>=const{Cell::new(null_mut())};
    static SAVED:Cell<Option<(isize,WINDOWPLACEMENT)>>=const{Cell::new(None)};
}

pub fn extra() -> (i32, i32) {
    EXTRA.get()
}
/// Draws `f` at logical (x, y) enlarged by `num / den`, so artwork can grow
/// with its card while text keeps its size.
pub fn zoomed(dc: HDC, x: i32, y: i32, num: i32, den: i32, f: impl FnOnce()) {
    unsafe {
        let saved = SaveDC(dc);
        offset(dc, x, y);
        ScaleViewportExtEx(dc, num, den, num, den, null_mut());
        f();
        RestoreDC(dc, saved);
    }
}
pub fn offset(dc: HDC, x: i32, y: i32) {
    let l = LAYOUT.get();
    unsafe {
        OffsetViewportOrgEx(dc, l.px(x), l.px(y), null_mut());
    }
}
/// Widest extra width the Base lighting page content takes before it stops
/// growing and centers instead.
pub const BASE: i32 = 400;
/// Same for the Blade power pages.
pub const POWER: i32 = 480;
/// Same for the device card grid.
pub const GRID: i32 = 1000;

/// How a page uses a window larger than the 1000 x 648 design: content grows
/// by up to `cap` extra units (`ex`), is centered horizontally with what is
/// left (`ox`), and sits a little below the header (`oy`) instead of floating
/// in the middle.
pub fn spread(cap: i32) -> (i32, i32, i32) {
    let (dx, dy) = extra();
    let ex = dx.min(cap);
    ((dx - ex) / 2, ex, (dy / 4).min(48))
}
/// Extra height the device grid cards share.
pub fn grid_height() -> i32 {
    let (_, dy) = extra();
    (dy - spread(GRID).2).clamp(0, 480)
}
fn place(id: i32, mut r: RECT) -> RECT {
    let (dx, dy) = extra();
    // (move right, grow wider, move down, grow taller)
    let (x, w, y, h) = match id {
        // Header, status bar and the Lighting studio.
        13 | 14 => (dx / 2, 0, 0, 0),
        90 | 91 => (dx, 0, 0, 0),
        10 => (0, dx, dy, 0),
        105..=110 | 130 | 131 | 141 | 142 => (0, 0, dy, 0),
        127 | 148 => (dx, 0, dy, 0),
        111..=120 | 125 | 126 | 132 | 143..=147 => (dx, 0, 0, 0),
        100..=104 | 121..=124 | 129 | 133..=140 => (0, 0, 0, 0),
        // Base page sidebar stays on the left edge, full height.
        1 | 7 => (0, 0, 0, 0),
        2 => (0, 0, 0, dy),
        9 => (0, 0, dy, 0),
        // Device cards fill the window in a 2 x 2 grid.
        92..=95 => {
            let (ox, ex, oy) = spread(GRID);
            let (col, row) = ((id - 92) % 2, (id - 92) / 2);
            let eh = grid_height();
            (ox + col * ex / 2, ex / 2, oy + row * eh / 2, eh / 2)
        }
        96 => {
            let (ox, ex, oy) = spread(GRID);
            (ox + ex, 0, oy, 0)
        }
        // Blade power pages.
        41..=45 | 53..=77 => {
            let (ox, ex, oy) = spread(POWER);
            match id {
                41 | 44 | 53 | 74..=76 => (ox + ex, 0, oy, 0),
                66 | 42 | 43 | 77 => (ox + ex / 2, 0, oy, 0),
                59..=61 => (ox + (id - 59) * ex / 6, ex / 6, oy, 0),
                62..=65 => (ox + (id - 62) * ex / 8, ex / 8, oy, 0),
                _ => (ox, 0, oy, 0),
            }
        }
        // Base page content: the name field widens, the rest keeps to the
        // right of the widened device picture.
        _ => {
            let (ox, ex, oy) = spread(BASE);
            match id {
                3 => (ox, ex, oy, 0),
                _ => (ox + ex, 0, oy, 0),
            }
        }
    };
    r.left += x;
    r.right += x + w;
    r.top += y;
    r.bottom += y + h;
    r
}
pub fn record(child: HWND, id: i32, x: i32, y: i32, width: i32, height: i32) {
    CHILDREN.with_borrow_mut(|v| {
        v.push((
            child,
            id,
            RECT {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            },
        ))
    });
}
pub fn logical(p: POINT) -> POINT {
    let l = LAYOUT.get();
    POINT {
        x: l.units(p.x - l.x),
        y: l.units(p.y - l.y),
    }
}
pub fn lparam(b: isize) -> isize {
    let p = logical(POINT {
        x: b as i16 as i32,
        y: (b >> 16) as i16 as i32,
    });
    // Outside the studio only the Blade power pages read the pointer.
    let (dx, dy) = if crate::studio::advanced() {
        (0, 0)
    } else {
        let (ox, _, oy) = spread(POWER);
        (ox, oy)
    };
    ((p.x - dx) as u16 as isize) | (((p.y - dy) as u16 as isize) << 16)
}
pub fn physical_rect(r: RECT) -> RECT {
    let l = LAYOUT.get();
    RECT {
        left: l.x + l.px(r.left),
        top: l.y + l.px(r.top),
        right: l.x + l.px(r.right),
        bottom: l.y + l.px(r.bottom),
    }
}
pub fn logical_rect(r: RECT) -> RECT {
    let l = LAYOUT.get();
    RECT {
        left: l.units(r.left),
        top: l.units(r.top),
        right: l.units(r.right),
        bottom: l.units(r.bottom),
    }
}
pub fn map(dc: HDC) {
    let l = LAYOUT.get();
    unsafe {
        SetMapMode(dc, MM_ANISOTROPIC);
        SetWindowExtEx(dc, l.d, l.d, null_mut());
        SetViewportExtEx(dc, l.n, l.n, null_mut());
    }
}
pub fn map_parent(dc: HDC) {
    map(dc);
    let l = LAYOUT.get();
    unsafe {
        SetViewportOrgEx(dc, l.x, l.y, null_mut());
    }
}
pub fn resize(w: HWND) {
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(w, &mut client) == 0 || client.right < 1 || client.bottom < 1 {
            return;
        }
        let mut l = Layout::fit(
            client.right,
            client.bottom,
            windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w),
        );
        EXTRA.set((
            (l.units(client.right) - 1000).max(0),
            (l.units(client.bottom) - 648).max(0),
        ));
        l.x = 0;
        l.y = 0;
        LAYOUT.set(l);
        let font = CreateFontW(
            -l.px(15),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            windows_sys::w!("Segoe UI"),
        );
        CHILDREN.with_borrow(|v| {
            for &(child, id, r) in v {
                let r = physical_rect(place(id, r));
                SetWindowPos(
                    child,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW,
                );
                if matches!(id, 1 | 2) {
                    SendMessageW(
                        child,
                        LB_SETITEMHEIGHT,
                        0,
                        l.px(if id == 1 { 54 } else { 36 }) as isize,
                    );
                }
                if matches!(id, 3..=6 | 10 | 28 | 29 | 118 | 123) && !font.is_null() {
                    SendMessageW(child, WM_SETFONT, font as usize, 0);
                    if id != 10 {
                        SendMessageW(
                            child,
                            windows_sys::Win32::UI::Controls::EM_SETMARGINS,
                            3,
                            (l.px(8) * 65537) as isize,
                        );
                    }
                }
            }
        });
        if !font.is_null() {
            let old = FONT.replace(font);
            if !old.is_null() {
                DeleteObject(old);
            }
        }
        RedrawWindow(
            w,
            std::ptr::null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        );
    }
}
pub fn cleanup() {
    let f = FONT.take();
    if !f.is_null() {
        unsafe {
            DeleteObject(f);
        }
    }
    CHILDREN.with_borrow_mut(Vec::clear);
}
pub fn fullscreen() -> bool {
    SAVED.get().is_some()
}
pub fn toggle(w: HWND) {
    unsafe {
        let flags = SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOOWNERZORDER;
        if let Some((style, placement)) = SAVED.take() {
            // Let SetWindowPlacement restore the maximize state and monitor.
            SetWindowLongPtrW(w, GWL_STYLE, style & !(WS_MAXIMIZE as isize));
            SetWindowPos(w, null_mut(), 0, 0, 0, 0, flags | SWP_NOMOVE | SWP_NOSIZE);
            SetWindowPlacement(w, &placement);
            return;
        }
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
        if GetWindowPlacement(w, &mut placement) == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let style = GetWindowLongPtrW(w, GWL_STYLE);
        SAVED.set(Some((style, placement)));
        if IsZoomed(w) != 0 {
            ShowWindow(w, SW_RESTORE);
        }
        let r = info.rcMonitor;
        SetWindowLongPtrW(
            w,
            GWL_STYLE,
            (style & !((WS_OVERLAPPEDWINDOW | WS_MAXIMIZE) as isize)) | WS_POPUP as isize,
        );
        SetWindowPos(
            w,
            null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            flags,
        );
    }
}
pub fn min_size(ptr: isize) {
    if ptr != 0 && !fullscreen() {
        unsafe {
            (*(ptr as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 850, y: 580 };
        }
    }
}
#[test]
fn scaled_hit_targets() {
    for (w, h) in [(1000, 648), (2560, 1600), (1920, 1080), (900, 700)] {
        let l = Layout::fit(w, h, 144);
        assert!(l.x >= 0 && l.y >= 0);
        for v in [0, 180, 600, 800, 1000] {
            assert!((l.units(l.px(v)) - v).abs() <= 1);
        }
    }
}

#[test]
fn controls_do_not_grow_with_maximization() {
    let l = Layout::fit(2544, 1480, 144);
    assert_eq!(l.px(16), 24);
    assert_eq!(l.px(54), 81);
    assert_eq!(Layout::fit(1920, 1080, 96).px(16), 16);
}
