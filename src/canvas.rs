//! Studio geometry in logical pixels at 100%. Drawing and marquee selection
//! traverse the same physical controls, including wide keys and perimeter LEDs.
use crate::block;
use windows_sys::Win32::Graphics::Gdi::*;

/// The canvas area at 100%: [x, y, width, height]. A maximized window adds
/// its extra logical space here, so the canvas grows instead of the controls.
pub fn view() -> Box2 {
    let (dx, dy) = crate::window::extra();
    [180, 136, 620 + dx, 460 + dy]
}
/// Centre of the canvas area, the origin for zoom and pan.
pub fn center() -> (i32, i32) {
    let [x, y, w, h] = view();
    (x + w / 2, y + h / 2)
}
/// Fit scale in thousandths: how much larger the devices draw at 100% zoom
/// because the canvas area is larger than the 620 x 460 design size.
pub fn scale() -> i32 {
    let [_, _, w, h] = view();
    (w * 1000 / 620).min(h * 1000 / 460).max(1000)
}
/// True when a logical point is inside the canvas area.
pub fn contains(x: i32, y: i32) -> bool {
    let [l, t, w, h] = view();
    (l..l + w).contains(&x) && (t..t + h).contains(&y)
}
fn inner() -> Box2 {
    let [x, y, w, h] = view();
    [x, y, x + w - 1, y + h - 1]
}
type Box2 = [i32; 4];
type Pan = (i32, i32);

/// Where each device picture sits on the canvas (620 x 460 units at 100%):
/// left, top and width; the height follows the picture. Basilisk, Huntsman,
/// Firefly, Blade. Like a desk: the laptop on the left, mouse and pad top
/// right, keyboard along the bottom.
const PLACE: [[f32; 3]; 4] = [
    [355., 15., 75.],
    [196., 150., 410.],
    [440., 10., 168.],
    [5., 40., 190.],
];
fn place(d: usize) -> FBox {
    let [x, y, w] = PLACE[d];
    [x, y, w, w / crate::device_art::aspect(d)]
}
type FBox = [f32; 4];
/// Every LED's box on the canvas, from the device pictures' baked LED boxes.
fn leds() -> &'static [(usize, FBox)] {
    use std::sync::OnceLock;
    static LEDS: OnceLock<Vec<(usize, FBox)>> = OnceLock::new();
    LEDS.get_or_init(|| {
        let mut v = Vec::new();
        for d in 0..4 {
            let [x, y, w, h] = place(d);
            for (i, [a, b, c, e]) in crate::device_art::leds(d) {
                v.push((i, [x + a * w, y + b * h, (c - a) * w, (e - b) * h]));
            }
        }
        v
    })
}
fn shapes(mut led: impl FnMut(usize, FBox)) {
    for &(i, b) in leds() {
        led(i, b);
    }
}
fn screen_f([x, y, w, h]: FBox, z: i32, pan: Pan) -> Box2 {
    let (cx, cy) = center();
    let k = (z * scale()) as f32 / 100_000.;
    let sx = |u: f32| (cx + pan.0) as f32 + (u - 310.) * k;
    let sy = |v: f32| (cy + pan.1) as f32 + (v - 230.) * k;
    let (l, t) = (sx(x).round() as i32, sy(y).round() as i32);
    [
        l,
        t,
        (sx(x + w).round() as i32 - l).max(1),
        (sy(y + h).round() as i32 - t).max(1),
    ]
}
pub fn positions() -> Vec<(f32, f32)> {
    let mut points = vec![(0.5, 0.5); 312];
    let mut known = vec![false; 312];
    shapes(|i, [x, y, w, h]| {
        points[i] = ((x + w / 2.) / 620., (y + h / 2.) / 460.);
        known[i] = true;
    });
    // Matrix addresses under wide keys take the position of the key to their left.
    for (base, cols) in [(216, 16), (3, 22)] {
        for i in base..base + 6 * cols {
            if !known[i] && i > base && (i - base) % cols != 0 {
                points[i] = points[i - 1];
            }
        }
    }
    let [x, y, w, h] = place(0);
    points[2] = ((x + w / 2.) / 620., (y + h / 2.) / 460.);
    points
}
fn intersects([x, y, w, h]: Box2, [l, t, r, b]: Box2) -> bool {
    x <= r && x + w > l && y <= b && y + h > t
}
pub fn hit((x, y, u, v): (i32, i32, i32, i32), zoom: i32, pan: Pan) -> Vec<usize> {
    let [l, t, r, b] = inner();
    let area = [
        x.min(u).max(l),
        y.min(v).max(t),
        x.max(u).min(r),
        y.max(v).min(b),
    ];
    let mut ids = Vec::new();
    if area[0] <= area[2] && area[1] <= area[3] {
        shapes(|id, b| {
            if intersects(screen_f(b, zoom, pan), area) {
                ids.push(id);
            }
        });
    }
    // A marquee covering every drawn key also covers matrix addresses
    // underneath wide keys. A partial marquee remains a precise key selection.
    for (base, cols) in [(216, 16), (3, 22)] {
        let range = base..base + 6 * cols;
        let mut complete = true;
        shapes(|id, _| {
            if range.contains(&id) && !ids.contains(&id) {
                complete = false;
            }
        });
        if complete {
            ids.extend(range);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

const BACKDROP: u32 = 0x2a2725;
/// The device pictures lit with the frame's colours, then an outline round
/// every selected LED.
pub fn paint(dc: HDC, colors: &[u32], selected: &[bool], zoom: i32, pan: Pan) {
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return;
    }
    let [x, y, w, h] = view();
    unsafe {
        IntersectClipRect(dc, x, y, x + w, y + h);
    }
    block(dc, x, y, w, h, BACKDROP);
    for d in 0..4 {
        let rect = screen_f(place(d), zoom, pan);
        if intersects(rect, inner()) {
            crate::device_art::draw(dc, d, rect, colors, BACKDROP);
        }
    }
    unsafe {
        let pen = CreatePen(PS_SOLID, 0, 0xffffff);
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let r = (zoom / 100).max(1) * 2;
        shapes(|id, b| {
            if selected.get(id).copied().unwrap_or_default() {
                let [x, y, w, h] = screen_f(b, zoom, pan);
                RoundRect(dc, x - 1, y - 1, x + w + 1, y + h + 1, r, r);
            }
        });
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(pen);
        RestoreDC(dc, saved);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The logical point at the centre of an LED's box at 100% with no pan.
    fn centre(id: usize) -> (i32, i32) {
        let &(_, b) = leds().iter().find(|(i, _)| *i == id).unwrap();
        let [x, y, w, h] = screen_f(b, 100, (0, 0));
        (x + w / 2, y + h / 2)
    }
    #[test]
    fn marquee_and_zoom() {
        // A click on a key selects exactly that key, on every keyboard.
        for id in [3 + 2 * 22 + 1, 216 + 2 * 16 + 1, 0, 1, 205] {
            let (x, y) = centre(id);
            assert_eq!(hit((x, y, x, y), 100, (0, 0)), vec![id], "LED {id}");
        }
        let all = hit((799, 595, 180, 136), 100, (0, 0));
        assert_eq!(all, (0..312).collect::<Vec<_>>());
        let points = positions();
        assert!(points[216..].iter().all(|&(x, _)| x < 0.32));
        assert!(points[3..135].iter().all(|&(x, _)| x > 0.31 && x < 0.99));
        // Zoomed and panned, the same key is still found under its new place.
        let &(_, b) = leds().iter().find(|(i, _)| *i == 0).unwrap();
        let [x, y, w, h] = screen_f(b, 200, (0, 300));
        assert_eq!(
            hit((x + w / 2, y + h / 2, x + w / 2, y + h / 2), 200, (0, 300)),
            vec![0]
        );
        assert!(hit((20, 120, 178, 500), 100, (-350, 0)).is_empty());
    }
}
/// Writes every LED's canvas box as JSON lines; used to fit device photos.
#[test]
#[ignore = "dev tool: dumps the LED layout"]
fn dump_layout() {
    let mut out = String::new();
    shapes(|i, [x, y, w, h]| out += &format!("[{i},{x},{y},{w},{h}]\n"));
    std::fs::write(std::env::var("LAYOUT_OUT").unwrap(), out).unwrap();
}
