//! Studio geometry in logical pixels at 100%. Drawing and marquee selection
//! traverse the same physical controls, including wide keys and perimeter LEDs.
use crate::{block, label, rounded};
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

fn screen([x, y, w, h]: Box2, z: i32, pan: Pan) -> Box2 {
    let (cx, cy) = center();
    let (cx, cy) = (cx + pan.0, cy + pan.1);
    let k = scale();
    let sx = |u| cx + (u - 310) * z * k / 100_000;
    let sy = |v| cy + (v - 230) * z * k / 100_000;
    [sx(x), sy(y), sx(x + w) - sx(x), sy(y + h) - sy(y)]
}
fn shapes(mut part: impl FnMut(Box2, i32, u32), mut led: impl FnMut(usize, Box2, &str)) {
    const BLACK: u32 = 0x111110;
    const EDGE: u32 = 0x515151;
    // Blade lid, hinge, palm rest and trackpad.
    // The tapered lid edge below this strip is a polygon drawn by paint().
    part([5, 170, 196, 4], 1, BLACK);
    part([25, 183, 156, 106], 2, EDGE);
    part([25, 184, 156, 105], 2, BLACK);
    part([56, 182, 94, 2], 0, 0x303031);
    part([76, 248, 54, 39], 1, 0x303031);
    part([77, 249, 52, 37], 1, BLACK);
    // Huntsman top plate and detachable wrist rest.
    part([209, 169, 215, 117], 6, EDGE);
    part([210, 170, 213, 115], 6, BLACK);
    part([211, 236, 211, 2], 1, 0x303030);
    for i in 0..22 {
        let left = 213 + i * 208 / 22;
        let width = 213 + (i + 1) * 208 / 22 - left;
        led(135 + i as usize, [left, 171, width, 2], "");
        let side = if i < 11 { 211 } else { 421 };
        let top = 173 + (i % 11) * 109 / 11;
        let height = 173 + (i % 11 + 1) * 109 / 11 - top;
        led(157 + i as usize, [side, top, 2, height], "");
        let start = 213 + i * 208 / 22;
        led(
            3 + 8 * 22 + i as usize,
            [start, 282, 213 + (i + 1) * 208 / 22 - start, 2],
            "",
        );
    }
    // Rows use matrix columns for addresses, physical spacing for the canvas.
    for (index, pitch, x, y) in [(216, 16, 36, 193), (3, 22, 215, 177)] {
        let laptop = index == 216;
        let mut add = |row: usize, col: usize, dx: i32, width: i32, name: &str| {
            let top = y + row as i32 * 9 + if !laptop && row > 0 { 3 } else { 0 };
            led(index + row * pitch + col, [x + dx, top, width - 1, 8], name);
        };
        add(0, 0, 0, 9, "Esc");
        for (i, s) in "F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12"
            .split_whitespace()
            .enumerate()
        {
            let pos = if laptop {
                9 + i * 9
            } else {
                17 + i * 9 + i / 4 * 5
            };
            add(0, i + if laptop { 1 } else { 2 }, pos as i32, 9, s);
        }
        if laptop {
            add(0, 13, 117, 9, "Pr");
            add(0, 14, 126, 9, "Del");
            add(0, 15, 135, 9, "Pwr");
        }
        for (r, col, start, letters) in [
            (1, 0, 0, "~ 1 2 3 4 5 6 7 8 9 0 - ="),
            (2, 1, 13, "Q W E R T Y U I O P [ ]"),
            (3, 1, 16, "A S D F G H J K L ; '"),
            (4, 2, 21, "Z X C V B N M , . /"),
        ] {
            for (i, k) in letters.split_whitespace().enumerate() {
                add(r, col + i, start + i as i32 * 9, 9, k);
            }
        }
        for (r, c, dx, w, s) in [
            (1, 13, 117, 18, "Back"),
            (2, 0, 0, 13, "Tab"),
            (2, 13, 121, 14, "\\"),
            (3, 0, 0, 16, "Caps"),
            (3, 13, 115, 20, "Enter"),
            (4, 0, 0, 21, "Shift"),
            (4, 13, 111, 24, "Shift"),
            (5, 0, 0, 13, "Ctrl"),
            (5, 1, 13, 10, "Win"),
            (5, 2, 23, 12, "Alt"),
            (5, 6, 35, 54, "Space"),
            (5, 10, 89, 12, "Alt"),
            (5, 11, 101, 10, "Fn"),
            (5, 12, 111, 11, if laptop { "<" } else { "Menu" }),
            (5, 13, 122, 13, if laptop { ">" } else { "Ctrl" }),
        ] {
            if !laptop || r != 5 {
                add(r, c, dx, w, s);
            }
        }
        if laptop {
            for (col, dx, width, name) in [
                (0, 0, 9, "Ctrl"),
                (1, 9, 9, "Fn"),
                (2, 18, 9, "Win"),
                (3, 27, 9, "Alt"),
                (6, 36, 54, "Space"),
                (10, 90, 9, "Alt"),
                (11, 99, 9, "Fn"),
                (12, 108, 9, "Ctrl"),
                (13, 117, 9, "<"),
                (15, 135, 9, ">"),
            ] {
                add(5, col, dx, width, name);
            }
            // The vertical arrows share one key-height on this chassis.
            led(index + 4 * pitch + 15, [x + 126, y + 45, 8, 4], "^");
            led(index + 5 * pitch + 14, [x + 126, y + 49, 8, 4], "v");
        } else {
            for (row, names) in [
                (0, "Pr Sc Pa"),
                (1, "Ins Ho Pg"),
                (2, "Del End Pg"),
                (5, "< v >"),
            ] {
                for (i, s) in names.split_whitespace().enumerate() {
                    add(row, 14 + i, 139 + i as i32 * 9, 9, s);
                }
            }
            add(4, 15, 148, 9, "^");
            for (r, names) in [
                (0, "|< > >| O"),
                (1, "# / * -"),
                (2, "7 8 9"),
                (3, "4 5 6"),
                (4, "1 2 3"),
            ] {
                for (i, s) in names.split_whitespace().enumerate() {
                    add(r, 17 + i, 169 + i as i32 * 9, 9, s);
                }
            }
            add(5, 17, 169, 18, "0");
            add(5, 19, 187, 9, ".");
            for (row, name) in [(2, "+"), (4, "Ent")] {
                led(
                    index + row * pitch + 20,
                    [x + 196, y + row as i32 * 9 + 3, 8, 17],
                    name,
                );
            }
        }
    }
    // Three Firefly strips, with five independently addressed LEDs per strip.
    part([433, 166, 182, 123], 10, EDGE);
    part([434, 167, 180, 121], 10, BLACK);
    part([497, 164, 54, 10], 4, 0x1b1b1b);
    part([523, 160, 2, 6], 0, BLACK);
    for j in 0..5 {
        let i = j as usize;
        led(201 + i, [436, 172 + 22 * j, 3, 22], "");
        led(206 + i, [439 + 34 * j, 282, 34, 3], "");
        led(211 + i, [609, 172 + 22 * (4 - j), 3, 22], "");
    }
    // Mouse wheel, logo and perimeter.
    part([519, 175, 2, 26], 1, 0x292929);
    led(2, [497, 212, 6, 31], "");
    led(2, [537, 210, 3, 35], "");
    led(2, [506, 251, 27, 3], "");
    part([500, 213, 14, 33], 6, 0x252525);
    part([504, 196, 34, 56], 14, EDGE);
    part([505, 197, 32, 54], 13, 0x171717);
    part([520, 197, 1, 28], 0, 0x383838);
    part([505, 224, 32, 1], 0, 0x363636);
    part([516, 201, 9, 16], 3, 0x050505);
    led(0, [518, 203, 5, 12], "");
    led(1, [517, 235, 9, 8], "");
}

pub fn positions() -> Vec<(f32, f32)> {
    let mut points = vec![(0.5, 0.5); 312];
    // Some keycaps occupy multiple matrix columns. Give every address a
    // physical fallback before refining the centers of drawn keycaps.
    for (base, cols, x, y, width) in [(216, 16, 36., 193., 144.), (3, 22, 215., 177., 207.)] {
        for i in 0..6 * cols {
            points[base + i] = (
                (x + (i % cols) as f32 * width / cols as f32 + 4.) / 620.,
                (y + 9. * (i / cols) as f32 + 4.) / 460.,
            );
        }
    }
    shapes(
        |_, _, _| {},
        |i, [x, y, w, h], _| {
            points[i] = ((2 * x + w) as f32 / 1240., (2 * y + h) as f32 / 920.);
        },
    );
    points[2] = (520. / 620., 232. / 460.);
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
        shapes(
            |_, _, _| {},
            |id, b, _| {
                if intersects(screen(b, zoom, pan), area) {
                    ids.push(id);
                }
            },
        );
    }
    // A marquee covering every drawn key also covers matrix addresses
    // underneath wide keys. A partial marquee remains a precise key selection.
    for (base, cols) in [(216, 16), (3, 22)] {
        let range = base..base + 6 * cols;
        let mut complete = true;
        shapes(
            |_, _, _| {},
            |id, _, _| {
                if range.contains(&id) && !ids.contains(&id) {
                    complete = false;
                }
            },
        );
        if complete {
            ids.extend(range);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

pub fn paint(dc: HDC, colors: &[u32], selected: &[bool], zoom: i32, pan: Pan) {
    let saved = unsafe { SaveDC(dc) };
    if saved == 0 {
        return;
    }
    unsafe {
        let [x, y, w, h] = view();
        IntersectClipRect(dc, x, y, x + w, y + h);
    }
    let [x, y, w, h] = view();
    block(dc, x, y, w, h, 0x373737);
    let draw = |[x, y, w, h]: Box2, r: i32, c| {
        if r > 0 {
            rounded(dc, x, y, w, h, r, c);
        } else {
            block(dc, x, y, w, h, c);
        }
    };
    // Tapered lid edge as one smooth polygon instead of stepped strips.
    {
        let corner = |u: i32, v: i32| {
            let [x, y, _, _] = screen([u, v, 0, 0], zoom, pan);
            windows_sys::Win32::Foundation::POINT { x, y }
        };
        let lid = [
            corner(5, 174),
            corner(201, 174),
            corner(181, 184),
            corner(25, 184),
        ];
        unsafe {
            let pen = SelectObject(dc, GetStockObject(NULL_PEN));
            let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
            let prev = SetDCBrushColor(dc, 0x111110);
            Polygon(dc, lid.as_ptr(), 4);
            SetDCBrushColor(dc, prev);
            SelectObject(dc, brush);
            SelectObject(dc, pen);
        }
    }
    shapes(
        |b, r, c| draw(screen(b, zoom, pan), r * zoom / 100, c),
        |id, b, text| {
            let rect = screen(b, zoom, pan);
            if !intersects(rect, inner()) {
                return;
            }
            let [x, y, w, h] = rect;
            let c = colors.get(id).copied().unwrap_or_default();
            let chosen = selected.get(id).copied().unwrap_or_default();
            let rad = if text.is_empty() { 0 } else { zoom / 100 };
            if chosen {
                draw([x - 1, y - 1, w + 2, h + 2], rad, 0xffffff);
            }
            draw(rect, rad, c);
            if !text.is_empty() {
                let inset = (zoom / 150).max(1);
                draw(
                    [x + inset, y + inset, w - 2 * inset, h - 2 * inset],
                    rad,
                    crate::dim(c, 40) + 0x101010,
                );
                if zoom >= 150 {
                    let size = (h * 3 / 5).min((w * 3 / 2) / (text.len() as i32)).min(15);
                    if size >= 7 {
                        label(
                            dc,
                            x + (w - size * text.len() as i32 / 2) / 2,
                            y + (h - size) / 2 - 1,
                            size,
                            0xf4f4f4,
                            text,
                        );
                    }
                }
            }
        },
    );
    unsafe {
        RestoreDC(dc, saved);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marquee_and_zoom() {
        assert_eq!(hit((432, 368, 432, 368), 100, (0, 0)), vec![3 + 5 * 22 + 6]);
        let all = hit((799, 595, 180, 136), 100, (0, 0));
        assert_eq!(all, (0..312).collect::<Vec<_>>());
        let points = positions();
        assert!(points[216..].iter().all(|&(x, _)| x < 0.31));
        assert!(points[3..135].iter().all(|&(x, _)| x > 0.34 && x < 0.69));
        for i in [0, 1, 2, 3, 201, 215, 216] {
            assert!(all.contains(&i));
        }
        assert_eq!(hit((490, 366, 490, 366), 200, (-420, 42)), vec![0]);
        assert!(hit((20, 120, 178, 500), 100, (-350, 0)).is_empty());
    }
}
/// Writes every LED's canvas box as JSON lines; used to fit device photos.
#[test]
#[ignore = "dev tool: dumps the LED layout"]
fn dump_layout() {
    let mut out = String::new();
    shapes(
        |_, _, _| {},
        |i, [x, y, w, h], name| out += &format!("[{i},{x},{y},{w},{h},{name:?}]\n"),
    );
    std::fs::write(std::env::var("LAYOUT_OUT").unwrap(), out).unwrap();
}
