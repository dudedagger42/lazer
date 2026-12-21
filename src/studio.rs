use super::*;
use editor::*;
use scenes::Colors;
use std::cell::RefCell;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

use std::cell::Cell;
const INITIAL: Colors = [[0x62ed66; 3]; 4];
thread_local! {
    static HOME:Cell<bool>=const{Cell::new(false)};
    static ADV:Cell<bool>=const{Cell::new(false)};
    static LAST_ADV:Cell<bool>=const{Cell::new(false)};
    static ONLINE:Cell<[bool;4]>=const{Cell::new([false;4])};
    static SLOTS:RefCell<Vec<Slot>>=const{RefCell::new(Vec::new())};
    static COLORS:Cell<Colors>=const{Cell::new(INITIAL)};
    static SYNCING:Cell<bool>=const{Cell::new(false)};
    static ED:RefCell<Editor>=RefCell::new(Editor::new());
    static STARTED:Cell<bool>=const{Cell::new(false)};
}
/// Restores the studio from the last session (called once at startup).
pub fn restore() {
    if let Some(layers) = scenes::load_session().filter(|l| !l.is_empty()) {
        ED.with_borrow_mut(|e| {
            e.doc.layers = layers;
            e.doc.active = 0;
            e.recall();
        });
    }
}
/// Saves the studio for the next start (called when Lazer closes).
pub fn save_session() {
    let _ = ED.with_borrow(|e| scenes::save_session(&e.doc.layers));
}
pub fn advanced() -> bool {
    ADV.get()
}
/// Whether Lighting was last left in Advanced, so the Lighting tab reopens there.
pub fn last_advanced() -> bool {
    LAST_ADV.get()
}
pub fn home() -> bool {
    HOME.get()
}
/// A card on the Devices page: a supported model (index into TARGETS), or
/// another Razer device that is detected but has no controls yet.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    Known(usize),
    Other { name: String, id: String },
}
/// Supported connected models first, then any other Razer devices; four cards at most.
pub fn slots(online: [bool; 4], others: Vec<(String, String)>) -> Vec<Slot> {
    (0..4)
        .filter(|&i| online[i])
        .map(Slot::Known)
        .chain(
            others
                .into_iter()
                .map(|(name, id)| Slot::Other { name, id }),
        )
        .take(4)
        .collect()
}
pub fn connected(w: HWND, online: [bool; 4], others: Vec<(String, String)>) {
    ONLINE.set(online);
    SLOTS.set(slots(online, others));
    if home() {
        show_cards(w);
    }
    if home() || advanced() {
        redraw(w);
    }
}
fn show_cards(w: HWND) {
    let n = SLOTS.with_borrow(Vec::len) as i32;
    for id in 92..=95 {
        unsafe {
            ShowWindow(
                GetDlgItem(w, id),
                if home() && id - 92 < n {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
        }
    }
}
fn slot(id: u32) -> Option<Slot> {
    SLOTS.with_borrow(|s| s.get((id - 92) as usize).cloned())
}
fn redraw(w: HWND) {
    unsafe {
        RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}
type Control = (i32, i32, i32, i32, i32, &'static str);
pub fn controls() -> Vec<Control> {
    let mut v = vec![
        (90, 664, 10, 72, 34, "Base"),
        (91, 742, 10, 112, 34, "Advanced"),
        (97, 630, 81, 142, 40, "Mouse DPI"),
        (143, 815, 313, 170, 23, "Rainbow"),
        (144, 906, 442, 35, 22, "-"),
        (145, 947, 442, 35, 22, "+"),
        (146, 815, 442, 35, 22, "-"),
        (147, 856, 442, 35, 22, "+"),
        (104, 187, 99, 146, 31, "Quick selections  \u{25be}"),
        (111, 621, 99, 32, 31, "-"),
        (119, 723, 99, 32, 31, "+"),
        (120, 760, 99, 36, 31, "Fit"),
        (121, 341, 99, 85, 31, "Preview"),
        (122, 434, 99, 68, 31, "Undo"),
        (129, 507, 99, 68, 31, "Redo"),
        (118, 822, 215, 155, 22, "#66ED62"),
        (123, 13, 62, 159, 22, "Everyday"),
        (124, 182, 60, 72, 29, "Load"),
        (125, 813, 60, 77, 29, "Save"),
        (126, 902, 60, 82, 29, "Delete"),
        (127, 814, 541, 109, 40, "Apply frame"),
        (148, 929, 541, 57, 40, "Live"),
        (128, 680, 72, 140, 36, "Blade power"),
        (130, 8, 417, 51, 28, "Hide"),
        (131, 117, 417, 55, 28, "Delete"),
        (132, 814, 468, 172, 32, "Clear selected"),
        (141, 63, 417, 25, 28, "\u{2191}"),
        (142, 91, 417, 23, 28, "\u{2193}"),
    ];
    for (i, t) in TARGETS[..4].iter().enumerate() {
        let n = i as i32;
        v.push((
            92 + n,
            24 + 484 * (n % 2),
            122 + 236 * (n / 2),
            468,
            224,
            t.name,
        ));
        v.push((100 + n, 7, 119 + n * 26, 166, 25, t.name));
    }
    for i in 0..6 {
        v.push((
            105 + i,
            6 + (i % 3) * 57,
            476 + 58 * (i / 3),
            54,
            55,
            EFFECTS[i as usize],
        ));
        v.push((112 + i, 813 + i * 29, 250, 28, 30, SWATCHES[i as usize]));
    }
    for i in 0..8 {
        v.push((133 + i, 7, 251 + 20 * i, 166, 20, "Layer"));
    }
    v
}
pub fn switch(w: HWND, devices: bool, advanced: bool, base: bool) {
    HOME.set(devices);
    ADV.set(advanced);
    crate::settings::devices_shown(w, devices);
    if advanced || base {
        LAST_ADV.set(advanced);
    }
    if !advanced {
        stop(w);
        unsafe {
            KillTimer(w, TIMER);
        }
    }
    // The device cards play the studio's effect too (preview only, ~20 fps).
    if devices && ED.with_borrow(|e| e.animated() && e.paused.is_none()) {
        unsafe {
            SetTimer(w, TIMER, 50, None);
        }
    }
    // Batch the show/hide of ~150 children into one repaint, so the page
    // appears at once instead of control by control.
    let batch = unsafe { IsWindowVisible(w) != 0 };
    unsafe {
        if batch {
            SendMessageW(w, WM_SETREDRAW, 0, 0);
        }
        for id in 1..=148 {
            if matches!(id, 10 | 13 | 14 | 40 | 41..=89) {
                continue;
            }
            let child = GetDlgItem(w, id);
            if child.is_null() {
                continue;
            }
            let visible = match id {
                90 | 91 => base || advanced,
                92..=95 => devices && SLOTS.with_borrow(|s| ((id - 92) as usize) < s.len()),
                96 => devices,
                97 => base && CURRENT.get() == 0,
                100..=127 | 129..=148 => advanced,
                128 => false,
                _ => !devices && !advanced && !power::visible(),
            };
            ShowWindow(child, if visible { SW_SHOWNA } else { SW_HIDE });
        }
        if batch {
            SendMessageW(w, WM_SETREDRAW, 1, 0);
            RedrawWindow(
                w,
                null(),
                null_mut(),
                RDW_ERASE | RDW_FRAME | RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
            return;
        }
    }
    redraw(w);
}
fn hex(c: u32) -> String {
    let [r, g, b, _] = c.to_le_bytes();
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn sync(w: HWND) {
    let (count, hex_value, visible, animation, paused, layer_count, cycle) = ED.with_borrow(|e| {
        let layer = e.layer();
        let first = e
            .selected
            .iter()
            .position(|s| *s)
            .and_then(|i| layer.colors[i]);
        (
            e.count(),
            first.map(hex).unwrap_or_default(),
            layer.visible,
            e.animated(),
            e.paused.is_some(),
            e.doc.layers.len(),
            layer.effect == 4,
        )
    });
    let wave = ED.with_borrow(|e| e.layer().effect == 2);
    unsafe {
        for i in 143..=147 {
            let show = wave || (i == 143 && ED.with_borrow(|e| e.layer().effect == 3));
            ShowWindow(GetDlgItem(w, i), if show { SW_SHOWNA } else { SW_HIDE });
        }
    }
    if !animation || paused {
        stop(w);
    }
    unsafe {
        set(
            w,
            127,
            if live() {
                "Stop"
            } else if animation && !paused {
                "Run effect"
            } else {
                "Apply frame"
            },
        );
        set(w, 148, "Still");
        EnableWindow(GetDlgItem(w, 148), (animation && !paused && !live()) as i32);
        EnableWindow(GetDlgItem(w, 127), 1);
        EnableWindow(GetDlgItem(w, 143), (count > 0) as i32);
    }
    SYNCING.set(true);
    set(w, 118, &hex_value);
    SYNCING.set(false);
    set(w, 130, if visible { "Hide" } else { "Show" });
    set(w, 121, if paused { "Play" } else { "Pause" });
    unsafe {
        for id in 112..=118 {
            EnableWindow(GetDlgItem(w, id), (count > 0 && !cycle) as i32);
        }
        for i in 0..8 {
            ShowWindow(
                GetDlgItem(w, 133 + i),
                if advanced() && i < layer_count as i32 {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
        }
        EnableWindow(GetDlgItem(w, 121), animation as i32);
        EnableWindow(GetDlgItem(w, 132), (count > 0) as i32);
        if advanced() && animation && !paused {
            // About 30 frames per second; each device worker drops frames it
            // cannot keep up with, so a slow device never delays the others.
            SetTimer(w, TIMER, 33, None);
        } else {
            KillTimer(w, TIMER);
        }
    }
    redraw(w);
}
pub fn edit(w: HWND) {
    if !advanced() || SYNCING.get() {
        return;
    }
    if let Some(c) = rgb(&field(w, 118)) {
        ED.with_borrow_mut(|e| {
            if e.count() > 0 {
                e.checkpoint();
                e.assign(Some(c));
            }
        });
        redraw(w);
    }
}
fn validate(w: HWND) -> Result<(), String> {
    let value = field(w, 118);
    if !value.is_empty() && rgb(&value).is_none() {
        return Err("Enter a color in #RRGGBB format.".into());
    }
    Ok(())
}
pub const TIMER: usize = 12;
pub fn tick(w: HWND) {
    if home() {
        for id in 92..=95 {
            unsafe {
                InvalidateRect(GetDlgItem(w, id), null(), 0);
            }
        }
        return;
    }
    send_latest(w);
    unsafe {
        InvalidateRect(
            w,
            &{
                let [x, y, w, h] = canvas::view();
                window::physical_rect(RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                })
            },
            0,
        );
    }
}
fn additive() -> bool {
    unsafe { GetKeyState(VK_CONTROL as i32) < 0 }
}
fn select_range(e: &mut Editor, lo: usize, hi: usize) {
    let add = additive();
    if !add {
        e.selected.fill(false);
    }
    let on = !add || !e.selected[lo..hi].iter().all(|v| *v);
    e.selected[lo..hi].fill(on);
}
fn quick(w: HWND) -> Result<(), String> {
    let mut ranges = vec![("All devices".to_string(), 0, COUNT)];
    for (i, (a, b)) in RANGES.iter().copied().enumerate() {
        ranges.push((TARGETS[i].name.into(), a, b));
        for (j, zone) in TARGETS[i].zones.iter().enumerate() {
            let (l, r) = match i {
                0 => (a + j, a + j + 1),
                1 => [(3, 135), (135, 179), (179, 201)][j],
                2 => (a + 5 * j, a + 5 * j + 5),
                _ => (0, 0),
            };
            ranges.push((format!("     {zone}"), l, r));
        }
    }
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return Err("Could not open selections.".into());
        }
        for (n, (name, _, _)) in ranges.iter().enumerate() {
            AppendMenuW(menu, MF_STRING, n + 1, wide(name).as_ptr());
        }
        let mut r = RECT::default();
        GetWindowRect(GetDlgItem(w, 104), &mut r);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            r.left,
            r.bottom,
            0,
            w,
            null(),
        );
        DestroyMenu(menu);
        if id > 0 {
            let (_, a, b) = ranges[id as usize - 1];
            ED.with_borrow_mut(|e| {
                if b > 0 {
                    select_range(e, a, b);
                } else {
                    if !additive() {
                        e.selected.fill(false);
                    }
                    for i in 0..96 {
                        if (i % 16) * 3 / 16 == id as usize - 15 {
                            e.selected[216 + i] = true;
                        }
                    }
                }
            });
        }
    }
    Ok(())
}
pub fn wheel(w: HWND, pt: POINT, delta: i32) {
    if !canvas::contains(pt.x, pt.y) {
        return;
    }
    thread_local! {static REM:Cell<i32>=const{Cell::new(0)};}
    let total = REM.get() + delta;
    REM.set(total % 120);
    if total.abs() >= 120 {
        ED.with_borrow_mut(|e| {
            let (cx, cy) = canvas::center();
            e.zoom_at(e.zoom + 25 * (total / 120), pt.x - cx, pt.y - cy)
        });
        redraw(w);
    }
}
pub fn pointer(w: HWND, msg: u32, b: isize) {
    let pt = (b as i16 as i32, (b >> 16) as i16 as i32);
    let (x, y) = pt;
    // The right panel shifts right by the extra width of a maximized window.
    let rx = x - window::extra().0;
    let down = matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN);
    let up = matches!(msg, WM_LBUTTONUP | WM_RBUTTONUP);
    if msg == WM_CAPTURECHANGED {
        ED.with_borrow_mut(|e| e.drag = None);
        return;
    }
    if down {
        let active = ED.with_borrow_mut(|e| {
            e.drag = if canvas::contains(x, y) {
                if msg == WM_RBUTTONDOWN {
                    Some(Drag::Pan(pt, e.pan))
                } else {
                    Some(Drag::Box(
                        pt,
                        pt,
                        if additive() {
                            e.selected.clone()
                        } else {
                            vec![false; COUNT]
                        },
                    ))
                }
            } else if (815..985).contains(&rx)
                && (292..318).contains(&y)
                && e.count() > 0
                && e.layer().effect != 4
            {
                e.checkpoint();
                Some(Drag::Hue)
            } else if (815..985).contains(&rx) && (392..423).contains(&y) && e.layer().effect != 0 {
                e.checkpoint();
                Some(Drag::Speed)
            } else {
                None
            };
            e.drag.is_some()
        });
        if !active {
            return;
        }
        unsafe {
            SetCapture(w);
        }
    }
    if !ED.with_borrow(|e| e.drag.is_some()) {
        return;
    }
    ED.with_borrow_mut(|e| {
        match &mut e.drag {
            Some(Drag::Box((sx, sy), end, base)) => {
                *end = pt;
                let r = ((*sx).min(x), (*sy).min(y), (*sx).max(x), (*sy).max(y));
                e.selected.clone_from(base);
                for i in canvas::hit(r, e.zoom, e.pan) {
                    e.selected[i] = !base[i];
                }
            }
            Some(Drag::Pan((sx, sy), (px, py))) => {
                let k = canvas::scale();
                let dx = (e.zoom - 100) * 310 * k / 100_000;
                let dy = (e.zoom - 100) * 230 * k / 100_000;
                e.pan = (
                    (*px + x - *sx).clamp(-dx, dx),
                    (*py + y - *sy).clamp(-dy, dy),
                );
            }
            Some(Drag::Hue) => e.assign(Some(hue((rx - 815).clamp(0, 169) as f32 / 170.))),
            Some(Drag::Speed) => {
                e.layer_mut().speed = ((rx - 815) * 100 / 169).clamp(1, 100) as u32
            }
            None => {}
        }
        if up {
            if matches!(e.drag, Some(Drag::Box(..))) {
                e.include();
            }
            e.drag = None;
        }
    });
    if up {
        unsafe {
            ReleaseCapture();
        }
        sync(w);
    } else {
        unsafe {
            InvalidateRect(w, null(), 0);
        }
    }
}
fn load_menu(w: HWND) -> Result<(), String> {
    let names = scenes::names()?;
    if names.is_empty() {
        return Err("Save a scene first.".into());
    }
    let n = unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return Err("Unable to open scene list.".into());
        }
        for (i, name) in names.iter().enumerate() {
            AppendMenuW(
                menu,
                MF_STRING,
                i + 1,
                wide(&name.replace('&', "&&")).as_ptr(),
            );
        }
        let mut pos = RECT::default();
        GetWindowRect(GetDlgItem(w, 124), &mut pos);
        let result = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            pos.left,
            pos.bottom,
            0,
            w,
            null(),
        );
        DestroyMenu(menu);
        result
    };
    if n > 0 {
        let name = &names[n as usize - 1];
        let colors = scenes::load(name)?;
        ED.with_borrow_mut(|e| {
            e.checkpoint();
            e.doc = Document {
                layers: colors,
                active: 0,
            };
            e.recall();
        });
        set(w, 123, name);
        sync(w);
        set(
            w,
            10,
            "Scene loaded. Select a layer to see its assigned keys.",
        );
    }
    Ok(())
}
pub fn command(w: HWND, id: i32) -> Result<(), String> {
    match id {
        13 => {
            power::show(w, false);
            switch(w, true, false, false);
            set(
                w,
                10,
                "Choose a device to edit its settings. Offline devices can still be configured locally.",
            );
        }
        90 => {
            tab(w, true);
            set(
                w,
                10,
                "Editing the device profile. Advanced scenes are separate.",
            );
        }
        91 => {
            power::show(w, false);
            if STARTED.get() {
                ED.with_borrow_mut(Editor::recall);
            }
            if !STARTED.replace(true)
                && let Ok(colors) = zone_colors(w)
            {
                let mut scene = COLORS.get();
                if CURRENT.get() == 4 {
                    scene = [colors; 4];
                } else {
                    scene[CURRENT.get()] = colors;
                }
                ED.with_borrow_mut(|e| {
                    e.layer_mut().colors = scenes::expand(scene).into_iter().map(Some).collect()
                });
            }
            switch(w, false, true, false);
            sync(w);
            set(
                w,
                10,
                "Add an effect, then drag over keys. Ctrl adds to the selection. Right-drag to pan.",
            );
        }
        92..=95 => {
            let i = match slot(id as u32) {
                Some(Slot::Known(i)) => i,
                Some(Slot::Other { name, id }) => {
                    set(
                        w,
                        10,
                        &format!(
                            "Lazer sees the {name} ({id}) but has no controls for it yet. Nothing is sent to it."
                        ),
                    );
                    return Ok(());
                }
                None => return Ok(()),
            };
            select(w, i)?;
            if i == 0 {
                tab(w, false);
                set(
                    w,
                    10,
                    "Edit sensitivity here or open Lighting to customize the mouse.",
                );
            }
        }
        96 => refresh(w)?,
        97 => tab(w, false),
        128 => return super::command(w, 40),
        _ if !advanced() => return Ok(()),

        100..=103 => {
            let (a, b) = RANGES[(id - 100) as usize];
            ED.with_borrow_mut(|e| {
                select_range(e, a, b);
                e.include();
            });
        }
        104 => {
            quick(w)?;
            ED.with_borrow_mut(Editor::include);
        }
        105..=110 => {
            ED.with_borrow_mut(|e| e.add((id - 105) as usize))?;
            set(
                w,
                10,
                "Drag across keys, choose a device or use Quick selections to assign this effect.",
            );
        }
        112..=117 => {
            set(w, 118, SWATCHES[(id - 112) as usize]);
        }
        111 | 119 | 120 => ED.with_borrow_mut(|e| {
            e.zoom_to(match id {
                111 => e.zoom - 50,
                119 => e.zoom + 50,
                _ => 100,
            })
        }),
        121 => ED.with_borrow_mut(|e| {
            if let Some(t) = e.paused.take() {
                e.start = std::time::Instant::now() - std::time::Duration::from_secs_f32(t);
            } else {
                e.paused = Some(e.time());
            }
        }),
        122 | 129 => ED.with_borrow_mut(|e| {
            e.history(id == 129);
            e.recall();
        }),
        130 => ED.with_borrow_mut(|e| {
            e.checkpoint();
            e.layer_mut().visible = !e.layer().visible;
        }),
        131 => ED.with_borrow_mut(|e| {
            e.checkpoint();
            if e.doc.layers.len() > 1 {
                e.doc.layers.remove(e.doc.active);
                e.doc.active = 0;
            } else {
                e.layer_mut().colors.fill(None);
            }
            e.recall();
        }),
        132 => ED.with_borrow_mut(|e| {
            e.checkpoint();
            e.assign(None);
            e.recall();
        }),
        133..=140 => {
            set(
                w,
                10,
                "Highlighted keys belong to this layer. Clear selected removes them from this effect.",
            );
            ED.with_borrow_mut(|e| {
                let i = (id - 133) as usize;
                if i < e.doc.layers.len() {
                    e.doc.active = i;
                    e.recall();
                }
            });
        }
        141 | 142 => ED.with_borrow_mut(|e| {
            let i = e.doc.active;
            let j = if id == 141 {
                i.saturating_sub(1)
            } else {
                (i + 1).min(e.doc.layers.len() - 1)
            };
            if i != j {
                e.checkpoint();
                e.doc.layers.swap(i, j);
                e.doc.active = j;
                e.recall();
            }
        }),
        143 => ED.with_borrow_mut(|e| {
            if e.count() > 0 {
                e.checkpoint();
                e.assign(Some(0xffffff));
            }
        }),
        144 | 145 => ED.with_borrow_mut(|e| {
            e.checkpoint();
            let layer = e.layer_mut();
            layer.angle = (layer.angle + if id == 144 { 345 } else { 15 }) % 360;
        }),
        146 | 147 => ED.with_borrow_mut(|e| {
            e.checkpoint();
            let layer = e.layer_mut();
            layer.width = if id == 146 {
                layer.width.saturating_sub(10).max(10)
            } else {
                (layer.width + 10).min(400)
            };
        }),
        124 => {
            stop(w);
            load_menu(w)?;
        }
        125 => {
            validate(w)?;
            ED.with_borrow(|e| scenes::save(field(w, 123).trim(), &e.doc.layers))?;
            set(w, 10, "Scene saved locally.");
        }
        126 => {
            let name = field(w, 123);
            let name = name.trim();
            scenes::load(name)?;
            if unsafe {
                MessageBoxW(
                    w,
                    wide(&format!("Delete scene {name}?")).as_ptr(),
                    wide("Lazer").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2,
                )
            } == IDYES
            {
                scenes::delete(name)?;
                set(
                    w,
                    10,
                    "Saved scene removed. The preview is still available.",
                );
            }
        }
        127 if live() || ED.with_borrow(|e| e.animated() && e.paused.is_none()) => {
            if live() {
                stop(w);
            } else {
                validate(w)?;
                begin(w)?;
            }
        }
        127 | 148 => {
            stop(w);
            validate(w)?;
            let colors = ED.with_borrow(Editor::frame);
            let result = peripheral::apply_pixels(&colors)?;
            if result.blade {
                keep_lit::applied(w, colors[216..].iter().any(|v| *v != 0));
            }
            set(w, 10, &result.message);
        }
        _ => {}
    }
    if advanced() {
        sync(w);
    }
    Ok(())
}
pub fn paint(dc: HDC) {
    if home() {
        let (ox, _, oy) = window::spread(window::GRID);
        window::offset(dc, ox, oy);
        label(dc, 26, 74, 24, WHITE, "Devices");
        let n = SLOTS.with_borrow(Vec::len);
        label(dc, 152, 82, 15, MUTED, &format!("{n} connected"));
        if n == 0 {
            let c = window::spread(window::GRID).1 / 2;
            icon(dc, 476 + c, 230, 48, MUTED, "\u{e7f4}");
            label(dc, 388 + c, 310, 20, WHITE, "No Razer devices found");
            label(
                dc,
                276 + c,
                346,
                15,
                MUTED,
                "Plug one in, then press F5. Lighting still works offline in the studio.",
            );
        }
        crate::settings::paint_notice(dc, window::spread(window::GRID).1);
    } else {
        editor_paint(dc);
    }
}
pub fn draw(item: &DRAWITEMSTRUCT) -> bool {
    let dc = item.hDC;
    let id = item.CtlID;
    let r = item.rcItem;
    match id {
        92..=95 => {
            fill(dc, r, BG);
            card(dc, 0, 0, r.right, r.bottom);
            let i = match slot(id) {
                Some(Slot::Known(i)) => i,
                Some(Slot::Other { name, id }) => {
                    other_card(dc, r, &name, &id);
                    return true;
                }
                None => return true,
            };
            // The device photo takes the left of the card and grows with it;
            // the text keeps its size and sits to the right of the picture.
            let my = (r.bottom - 224) / 2;
            icon(dc, r.right - 43, 101 + my, 18, green(), "\u{e76c}");
            let pw = (r.right - 290).max(150);
            let frame = ED.with_borrow(Editor::frame);
            crate::device_art::draw(dc, i, [14, 10, pw, r.bottom - 20], &frame, crate::PANEL);
            let tx = 14 + pw + 18 - 204;
            window::offset(dc, tx, my);
            label(dc, 204, 55, 23, WHITE, TARGETS[i].name);
            label(
                dc,
                204,
                91,
                15,
                MUTED,
                [
                    "Sensitivity and lighting",
                    "Keyboard lighting",
                    "Mouse mat lighting",
                    "Keyboard lighting and power",
                ][i],
            );
            label(
                dc,
                204,
                139,
                15,
                if ONLINE.get()[i] { green() } else { MUTED },
                if ONLINE.get()[i] {
                    "Connected"
                } else {
                    "Offline"
                },
            );
            window::offset(dc, -tx, -my);
        }
        _ if studio_button(dc, id, r, item.itemState & 1 != 0) => {}
        _ => return false,
    }
    focus_mark(dc, item);
    true
}

/// A Razer device Lazer recognises but can't control: its name, ID and an icon.
fn other_card(dc: HDC, r: RECT, name: &str, id: &str) {
    let lower = name.to_lowercase();
    let glyph = if [
        "blackwidow",
        "huntsman",
        "ornata",
        "cynosa",
        "deathstalker",
        "keyboard",
    ]
    .iter()
    .any(|k| lower.contains(k))
    {
        "\u{e765}"
    } else if [
        "mouse",
        "basilisk",
        "deathadder",
        "viper",
        "naga",
        "cobra",
        "orochi",
    ]
    .iter()
    .any(|k| lower.contains(k))
    {
        "\u{e962}"
    } else if ["kraken", "barracuda", "blackshark", "headset"]
        .iter()
        .any(|k| lower.contains(k))
    {
        "\u{e7f6}"
    } else {
        "\u{e772}"
    };
    let my = (r.bottom - 224) / 2;
    let pw = (r.right - 290).max(150);
    icon(dc, 14 + pw / 2 - 40, r.bottom / 2 - 40, 80, MUTED, glyph);
    let tx = 14 + pw + 18 - 204;
    window::offset(dc, tx, my);
    let name = name.trim_start_matches("Razer ");
    // Long product names wrap onto two lines instead of being cut off.
    if name.chars().count() > 18 {
        let mid = name.len() / 2;
        let cut = name[..mid]
            .rfind(' ')
            .or_else(|| name[mid..].find(' ').map(|i| i + mid))
            .unwrap_or(mid);
        label(dc, 204, 30, 20, WHITE, name[..cut].trim());
        label(dc, 204, 56, 20, WHITE, name[cut..].trim());
    } else {
        label(dc, 204, 55, 23, WHITE, name);
    }
    label(
        dc,
        204,
        91,
        15,
        MUTED,
        &format!("Detected   \u{00b7}   {id}"),
    );
    label(dc, 204, 139, 15, MUTED, "Not supported yet");
    window::offset(dc, -tx, -my);
}
fn editor_paint(dc: HDC) {
    ED.with_borrow(|e| {
        let (dx, dy) = window::extra();
        block(dc, 0, 55, 1000 + dx, 541 + dy, PANEL);
        block(dc, 0, 55, 1000 + dx, 39, SIDEBAR);
        block(dc, 180, 94, 620 + dx, 42, SIDEBAR);
        label(dc, 448 + dx / 2, 65, 14, green(), "LIGHTING STUDIO");
        label(dc, 12, 98, 12, MUTED, "DEVICES");
        label(dc, 12, 230, 12, MUTED, "EFFECT LAYERS");
        label(dc, 12, 454 + dy, 12, MUTED, "ADD EFFECT");
        for y in [225, 449 + dy] {
            block(dc, 0, y, 180, 1, INPUT);
        }
        label(dc, 664 + dx, 106, 14, WHITE, &format!("{}%", e.zoom));
        // Everything in the right panel moves with the right edge.
        window::offset(dc, dx, 0);
        let layer = e.layer();
        let color = if e.count() > 0 { WHITE } else { MUTED };
        label(dc, 815, 105, 18, green(), EFFECTS[layer.effect]);
        label(dc, 815, 140, 14, MUTED, &format!("{} selected", e.count()));
        label(dc, 815, 175, 12, color, "COLOR");
        let sw = e
            .selected
            .iter()
            .position(|v| *v)
            .and_then(|i| layer.colors[i])
            .unwrap_or(INPUT);
        rounded(dc, 925, 171, 59, 21, 4, sw);
        for i in 0..170 {
            block(
                dc,
                815 + i,
                293,
                1,
                18,
                if e.count() > 0 {
                    hue(i as f32 / 170.)
                } else {
                    INPUT
                },
            );
        }
        label(dc, 815, 342, 12, MUTED, "PROPERTIES");
        if layer.effect != 0 {
            label(
                dc,
                815,
                370,
                14,
                WHITE,
                &format!("Speed     {}", layer.speed),
            );
            rounded(dc, 815, 404, 170, 4, 2, INPUT);
            rounded(
                dc,
                815,
                404,
                (layer.speed * 169 / 100) as i32,
                4,
                2,
                green(),
            );
            rounded(
                dc,
                809 + (layer.speed * 169 / 100) as i32,
                400,
                12,
                12,
                6,
                green(),
            );
        } else {
            label(dc, 815, 372, 14, MUTED, "Steady color");
        }
        if layer.effect == 2 {
            label(dc, 815, 423, 13, WHITE, &format!("Width  {}%", layer.width));
            label(
                dc,
                906,
                423,
                13,
                WHITE,
                &format!("Angle  {}\u{b0}", layer.angle),
            );
        }
        label(dc, 815, 513, 12, MUTED, "CONNECTED DEVICES");
        window::offset(dc, -dx, 0);
        canvas::paint(dc, &e.frame(), &e.selected, e.zoom, e.pan);
        if let Some(Drag::Box(a, b, _)) = e.drag {
            let [x, y, w, h] = canvas::view();
            let r = RECT {
                left: a.0.min(b.0).max(x),
                top: a.1.min(b.1).max(y),
                right: a.0.max(b.0).min(x + w - 1),
                bottom: a.1.max(b.1).min(y + h - 1),
            };
            unsafe {
                DrawFocusRect(dc, &r);
            }
        }
    });
}
fn studio_button(dc: HDC, id: u32, r: RECT, pressed: bool) -> bool {
    if !matches!(id,100..=103|105..=110|112..=117|133..=140) {
        return false;
    }
    fill(dc, r, PANEL);
    ED.with_borrow(|e| match id {
        100..=103 => {
            let i = (id - 100) as usize;
            let (a, b) = RANGES[i];
            let yes = e.selected[a..b].iter().any(|v| *v);
            if yes || pressed {
                fill(dc, r, tint());
            }
            rounded(
                dc,
                5,
                10,
                6,
                6,
                3,
                if ONLINE.get()[i] { green() } else { MUTED },
            );
            label(
                dc,
                18,
                3,
                14,
                if yes { green() } else { WHITE },
                TARGETS[i].name,
            );
        }
        105..=110 => {
            let i = (id - 105) as usize;
            let c = if pressed {
                WHITE
            } else if e.layer().effect == i {
                green()
            } else {
                MUTED
            };
            effect_icons::draw(dc, 15, 4, i, c);
            label(dc, 7, 32, 12, c, EFFECTS[i]);
        }
        112..=117 => rounded(
            dc,
            2,
            2,
            24,
            26,
            5,
            if e.count() > 0 && e.layer().effect != 4 {
                rgb(SWATCHES[(id - 112) as usize]).unwrap()
            } else {
                INPUT
            },
        ),
        _ => {
            let i = (id - 133) as usize;
            if let Some(l) = e.doc.layers.get(i) {
                if e.doc.active == i {
                    fill(dc, r, tint());
                }
                let c = if !l.visible {
                    MUTED
                } else if e.doc.active == i {
                    green()
                } else {
                    WHITE
                };
                label(
                    dc,
                    6,
                    1,
                    13,
                    c,
                    &format!("{}   {}", i + 1, EFFECTS[l.effect]),
                );
                label(
                    dc,
                    127,
                    1,
                    13,
                    c,
                    &if l.visible {
                        l.colors.iter().flatten().count().to_string()
                    } else {
                        "Off".into()
                    },
                );
            }
        }
    });
    true
}

// Each device owns one HID handle. A slow device skips intermediate frames
// without blocking any other device or creating a queue of obsolete frames.
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
const STARTING: u8 = 0;
const RUNNING: u8 = 1;
const UNCONFIRMED: u8 = 2;
const FAILED: u8 = 3;
const GIVE_UP: std::time::Duration = std::time::Duration::from_secs(5);
struct Output {
    device: usize,
    tx: std::sync::mpsc::SyncSender<Arc<Vec<u32>>>,
    worker: Option<std::thread::JoinHandle<()>>,
    status: Arc<AtomicU8>,
    last: u8,
}
impl Output {
    fn spawn(
        device: usize,
        mut send: impl FnMut(&[u32]) -> Result<&'static str, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Arc<Vec<u32>>>(0);
        let status = Arc::new(AtomicU8::new(STARTING));
        let state = status.clone();
        let (a, b) = RANGES[device];
        let worker = std::thread::Builder::new()
            .name(format!("studio-{device}"))
            .spawn(move || {
                let mut prior = Vec::new();
                // A busy reply or a competing reader can fail one frame.
                // Keep streaming; give up only after errors for GIVE_UP.
                let mut failing: Option<std::time::Instant> = None;
                while let Ok(frame) = rx.recv() {
                    let colors = &frame[a..b];
                    if prior == colors {
                        continue;
                    }
                    let next = match send(colors) {
                        Ok("unconfirmed") => UNCONFIRMED,
                        Ok(_) => RUNNING,
                        Err(_) => {
                            let since = *failing.get_or_insert_with(std::time::Instant::now);
                            if since.elapsed() >= GIVE_UP {
                                state.store(FAILED, Ordering::Relaxed);
                                break;
                            }
                            prior.clear();
                            state.store(UNCONFIRMED, Ordering::Relaxed);
                            std::thread::sleep(std::time::Duration::from_millis(100));
                            continue;
                        }
                    };
                    failing = None;
                    state.store(next, Ordering::Relaxed);
                    prior.clear();
                    prior.extend_from_slice(colors);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            device,
            tx,
            worker: Some(worker),
            status,
            last: STARTING,
        })
    }
}
#[derive(Default)]
struct Stream(Vec<Output>);
impl Drop for Stream {
    fn drop(&mut self) {
        for mut output in self.0.drain(..) {
            drop(output.tx);
            if let Some(worker) = output.worker.take() {
                let _ = worker.join();
            }
        }
    }
}
thread_local! {static STREAM:RefCell<Option<Stream>>=const{RefCell::new(None)};}
pub fn live() -> bool {
    STREAM.with_borrow(Option::is_some)
}
fn begin(w: HWND) -> Result<(), String> {
    let mut stream = Stream::default();
    for (i, online) in ONLINE.get().into_iter().enumerate() {
        if !online {
            continue;
        }
        stream.0.push(Output::spawn(i, peripheral::live_sender(i))?);
    }
    if stream.0.is_empty() {
        return Err("Connect a supported device first.".into());
    }
    STREAM.set(Some(stream));
    set(
        w,
        10,
        "Live lighting started. Leave Advanced or click Stop to end playback.",
    );
    Ok(())
}
pub fn stop(w: HWND) {
    if let Some(s) = STREAM.take() {
        drop(s);
        set(w, 127, "Run effect");
        unsafe {
            EnableWindow(GetDlgItem(w, 148), 1);
        }
        set(w, 10, "Live output stopped. Devices retain the last frame.");
    }
}
fn send_latest(w: HWND) {
    let (done, info) = STREAM.with_borrow_mut(|s| {
        let Some(s) = s else {
            return (false, None);
        };
        let frame = Arc::new(ED.with_borrow(Editor::frame));
        let mut changed = false;
        let mut any = false;
        for out in &mut s.0 {
            let status = if out.worker.as_ref().is_some_and(|t| t.is_finished()) {
                FAILED
            } else {
                out.status.load(Ordering::Relaxed)
            };
            changed |= status != out.last;
            out.last = status;
            if status != FAILED {
                any = true;
                let _ = out.tx.try_send(frame.clone());
            }
        }
        let info = changed.then(|| {
            s.0.iter()
                .map(|out| {
                    let state = match out.last {
                        RUNNING => "playing",
                        UNCONFIRMED => "unconfirmed",
                        FAILED => "failed",
                        _ => "starting",
                    };
                    format!("{}  {state}", TARGETS[out.device].name)
                })
                .collect::<Vec<_>>()
                .join("   /   ")
        });
        (!any, info)
    });
    if done {
        stop(w);
        sync(w);
    }
    if let Some(info) = info {
        set(w, 10, &info);
    }
}
#[test]
fn missing_ack_does_not_stop_wave() {
    use std::sync::mpsc::channel;
    let (tx, rx) = channel();
    let out = Output::spawn(3, move |colors| {
        tx.send(colors[0]).unwrap();
        Ok("unconfirmed")
    })
    .unwrap();
    for color in [1, 2] {
        out.tx.send(Arc::new(vec![color; COUNT])).unwrap();
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(),
            color
        );
    }
    drop(Stream(vec![out]));
}
#[test]
fn busy_reply_does_not_stop_wave() {
    use std::sync::mpsc::channel;
    let (tx, rx) = channel();
    let mut first = true;
    let out = Output::spawn(3, move |colors| {
        tx.send(colors[0]).unwrap();
        if std::mem::take(&mut first) {
            return Err("Rejected 0f/03 (status 3)".into());
        }
        Ok("accepted")
    })
    .unwrap();
    for color in [1, 2] {
        out.tx.send(Arc::new(vec![color; COUNT])).unwrap();
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(),
            color
        );
    }
    assert_eq!(out.status.load(Ordering::Relaxed), RUNNING);
    drop(Stream(vec![out]));
}
