use super::*;
use scenes::Colors;
use std::cell::Cell;
const INITIAL: Colors = [[0x62ed66; 3]; 4];
thread_local! {
    static HOME:Cell<bool>=const{Cell::new(false)};
    static ADV:Cell<bool>=const{Cell::new(false)};
    static ONLINE:Cell<[bool;4]>=const{Cell::new([false;4])};
    static COLORS:Cell<Colors>=const{Cell::new(INITIAL)};
    static SYNCING:Cell<bool>=const{Cell::new(false)};
    static SELECTED:Cell<u16>=const{Cell::new(1)};
    static ZONE:Cell<usize>=const{Cell::new(0)};
    static PREVIOUS:Cell<Option<Colors>>=const{Cell::new(None)};
    static STARTED:Cell<bool>=const{Cell::new(false)};
}
pub fn advanced() -> bool {
    ADV.get()
}
pub fn home() -> bool {
    HOME.get()
}
pub fn connected(w: HWND, online: [bool; 4]) {
    ONLINE.set(online);
    if home() {
        unsafe {
            ShowWindow(
                GetDlgItem(w, 128),
                if online[3] { SW_SHOWNA } else { SW_HIDE },
            );
        }
    }
    if home() || advanced() {
        redraw(w);
    }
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
        (96, 848, 73, 128, 35, "Rescan"),
        (97, 630, 81, 142, 40, "Mouse DPI"),
        (118, 704, 209, 240, 23, "#66ED62"),
        (119, 700, 309, 119, 34, "Fill device"),
        (120, 827, 309, 119, 34, "Fill all"),
        (121, 700, 351, 119, 34, "Spectrum"),
        (122, 827, 351, 119, 34, "Undo"),
        (123, 704, 429, 240, 23, "Everyday"),
        (124, 700, 472, 76, 34, "Load"),
        (125, 783, 472, 76, 34, "Save"),
        (126, 866, 472, 80, 34, "Delete"),
        (127, 700, 521, 246, 40, "Apply scene"),
        (128, 680, 72, 140, 36, "Blade power"),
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
        let (x, y) = origin(i);
        for j in 0..3 {
            v.push((
                100 + n * 3 + j,
                x + 179,
                y + 58 + j * 49,
                124,
                40,
                t.zones[j as usize],
            ));
        }
    }
    for i in 0..6 {
        v.push((112 + i, 699 + i * 42, 251, 40, 40, SWATCHES[i as usize]));
    }
    v
}
fn origin(i: usize) -> (i32, i32) {
    (20 + 328 * (i as i32 % 2), 116 + 237 * (i as i32 / 2))
}
pub fn switch(w: HWND, devices: bool, advanced: bool, base: bool) {
    HOME.set(devices);
    ADV.set(advanced);
    unsafe {
        for id in 1..=128 {
            if matches!(id, 10 | 13 | 14 | 40 | 41..=89) {
                continue;
            }
            let child = GetDlgItem(w, id);
            if child.is_null() {
                continue;
            }
            let visible = match id {
                90 | 91 => base || advanced,
                92..=96 => devices,
                97 => base && CURRENT.get() == 0,
                100..=127 => advanced,
                128 => devices && ONLINE.get()[3],
                _ => !devices && !advanced && !power::visible(),
            };
            ShowWindow(child, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }
    redraw(w);
}
fn hex(c: u32) -> String {
    let [r, g, b, _] = c.to_le_bytes();
    format!("#{r:02X}{g:02X}{b:02X}")
}
fn sync(w: HWND) {
    let i = ZONE.get();
    SYNCING.set(true);
    set(w, 118, &hex(COLORS.get()[i / 3][i % 3]));
    SYNCING.set(false);
    redraw(w);
}
pub fn edit(w: HWND) {
    if !advanced() || SYNCING.get() {
        return;
    }
    let Some(c) = rgb(&field(w, 118)) else {
        return;
    };
    let mut colors = COLORS.get();
    for (i, color) in colors.iter_mut().flatten().enumerate() {
        if selected(i) {
            *color = c;
        }
    }
    if colors != COLORS.get() {
        PREVIOUS.set(Some(COLORS.replace(colors)));
        redraw(w);
    }
}
fn selected(i: usize) -> bool {
    SELECTED.get() & (1 << i) != 0
}
fn hit(x: i32, y: i32) -> Option<usize> {
    for i in 0..4 {
        let (left, top) = origin(i);
        let (x, y) = (x - left - 5, y - top - 2);
        if !(0..170).contains(&x) || !(0..222).contains(&y) {
            continue;
        }
        let zone = match i {
            0 if (58..115).contains(&x) && y < 85 => 0,
            0 if (53..120).contains(&x) && y >= 110 => 1,
            0 => 2,
            1 if y < 115 => 0,
            1 if y < 132 => 1,
            1 => 2,
            2 if y >= 150 => 1,
            2 if x < 45 => 0,
            2 if x >= 125 => 2,
            2 => 1,
            _ if x < 67 => 0,
            _ if x < 112 => 1,
            _ => 2,
        };
        return Some(i * 3 + zone);
    }
    None
}
pub fn click(w: HWND, b: isize) {
    if let Some(i) = hit(b as i16 as i32, (b >> 16) as i16 as i32)
        && let Err(e) = command(w, 100 + i as i32)
    {
        set(w, 10, &e);
    }
}
fn validate(w: HWND) -> Result<(), String> {
    rgb(&field(w, 118)).ok_or("Enter a six-digit #RRGGBB color before continuing.")?;
    Ok(())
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
        PREVIOUS.set(Some(COLORS.replace(colors)));
        set(w, 123, name);
        sync(w);
        set(
            w,
            10,
            "Scene loaded for preview. Apply scene sends colors to connected devices.",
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
            if !STARTED.replace(true)
                && let Ok(colors) = zone_colors(w)
            {
                let mut scene = COLORS.get();
                if CURRENT.get() == 4 {
                    scene = [colors; 4];
                } else {
                    scene[CURRENT.get()] = colors;
                }
                COLORS.set(scene);
            }
            switch(w, false, true, false);
            sync(w);
            set(
                w,
                10,
                "Click a device or zone. Ctrl-click to select multiple zones, then choose a color.",
            );
        }
        92..=95 => {
            select(w, (id - 92) as usize)?;
            if id == 92 {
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
        100..=111 => {
            validate(w)?;
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL};
            let i = (id - 100) as usize;
            let mut mask = 1u16 << i;
            if unsafe { GetKeyState(VK_CONTROL as i32) } < 0 && SELECTED.get() != mask {
                mask ^= SELECTED.get();
            }
            SELECTED.set(mask);
            ZONE.set(if selected(i) {
                i
            } else {
                mask.trailing_zeros() as usize
            });
            sync(w);
        }
        112..=117 => set(w, 118, SWATCHES[(id - 112) as usize]),
        119..=121 => {
            validate(w)?;
            let mut c = COLORS.get();
            PREVIOUS.set(Some(c));
            let i = ZONE.get();
            let col = c[i / 3][i % 3];
            match id {
                119 => c[i / 3] = [col; 3],
                120 => c = [[col; 3]; 4],
                _ => {
                    for (j, v) in c.iter_mut().flatten().enumerate() {
                        *v = rgb(SWATCHES[j % 6]).unwrap();
                    }
                }
            }
            COLORS.set(c);
            sync(w);
        }
        122 => {
            if let Some(old) = PREVIOUS.take() {
                COLORS.set(old);
            }
            sync(w);
        }
        124 => load_menu(w)?,
        125 => {
            validate(w)?;
            scenes::save(field(w, 123).trim(), COLORS.get())?;
            set(w, 10, "Scene saved locally. No device settings changed.");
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
        127 => {
            validate(w)?;
            let colors = COLORS.get();
            let result = peripheral::apply_scene(colors)?;
            if result.blade {
                keep_lit::applied(w, colors[3] != [0; 3]);
            }
            set(w, 10, &result.message);
        }
        _ => {}
    }
    Ok(())
}
fn picture(dc: HDC, i: usize, x: i32, y: i32, c: [u32; 3]) {
    if i == 0 {
        art::mouse(dc, x, y, c);
    } else {
        art::peripheral(dc, x, y, TARGETS[i].pid, c);
    }
}
pub fn paint(dc: HDC) {
    if home() {
        label(dc, 26, 74, 24, WHITE, "Devices");
        let n = ONLINE.get().into_iter().filter(|b| *b).count();
        label(dc, 152, 82, 15, MUTED, &format!("{n} connected"));
    } else {
        label(dc, 22, 69, 24, WHITE, "Lighting studio");
        label(dc, 220, 79, 14, MUTED, "Static scene    /    12 zones");
        for (i, t) in TARGETS[..4].iter().enumerate() {
            let (x, y) = origin(i);
            card(dc, x, y, 318, 226);
            picture(dc, i, x + 5, y + 2, COLORS.get()[i]);
            label(dc, x + 179, y + 15, 16, WHITE, t.name);
            label(
                dc,
                x + 179,
                y + 35,
                12,
                if ONLINE.get()[i] { GREEN } else { MUTED },
                if ONLINE.get()[i] {
                    "Connected"
                } else {
                    "Offline"
                },
            );
        }
        card(dc, 678, 116, 292, 463);
        let n = ZONE.get();
        if SELECTED.get().count_ones() > 1 {
            label(
                dc,
                700,
                136,
                19,
                WHITE,
                &format!("{} zones selected", SELECTED.get().count_ones()),
            );
            label(dc, 700, 171, 13, GREEN, "MULTI-SELECT");
        } else {
            label(dc, 700, 136, 19, WHITE, TARGETS[n / 3].name);
            label(dc, 700, 171, 13, GREEN, TARGETS[n / 3].zones[n % 3]);
        }
        rounded(dc, 700, 202, 246, 36, 8, INPUT);
        block(dc, 700, 399, 246, 1, LINE);
        label(dc, 700, 404, 13, MUTED, "Scene name");
        rounded(dc, 700, 424, 246, 35, 8, INPUT);
    }
    block(dc, 0, 598, 1000, 1, LINE);
    icon(dc, 18, 617, 16, MUTED, "\u{e946}");
}
pub fn draw(item: &DRAWITEMSTRUCT) -> bool {
    let dc = item.hDC;
    let id = item.CtlID;
    let r = item.rcItem;
    match id {
        92..=95 => {
            let i = (id - 92) as usize;
            fill(dc, r, BG);
            card(dc, 0, 0, r.right, r.bottom);
            picture(dc, i, 15, 1, COLORS.get()[i]);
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
                if ONLINE.get()[i] { GREEN } else { MUTED },
                if ONLINE.get()[i] {
                    "Connected"
                } else {
                    "Offline"
                },
            );
            icon(dc, 425, 101, 18, GREEN, "\u{e76c}");
        }
        100..=111 => {
            let i = (id - 100) as usize;
            fill(dc, r, PANEL);
            rounded(
                dc,
                0,
                0,
                r.right,
                r.bottom,
                8,
                if selected(i) { GREEN } else { INPUT },
            );
            rounded(
                dc,
                1,
                1,
                r.right - 2,
                r.bottom - 2,
                7,
                if selected(i) { TINT } else { INPUT },
            );
            rounded(dc, 9, 12, 16, 16, 5, COLORS.get()[i / 3][i % 3]);
            label(dc, 32, 11, 13, WHITE, TARGETS[i / 3].zones[i % 3]);
        }
        112..=117 => {
            fill(dc, r, PANEL);
            rounded(
                dc,
                2,
                2,
                36,
                36,
                9,
                rgb(SWATCHES[(id - 112) as usize]).unwrap(),
            );
        }
        _ => return false,
    }
    if item.itemState & 17 != 0 {
        unsafe {
            DrawFocusRect(dc, &r);
        }
    }
    true
}

#[test]
fn preview_zones_match_device_layouts() {
    for (i, points) in [
        [(85, 40), (85, 155), (18, 135)],
        [(30, 70), (40, 121), (80, 152)],
        [(8, 90), (70, 166), (163, 80)],
        [(20, 142), (86, 145), (142, 151)],
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y) = origin(i);
        for (zone, (dx, dy)) in points.into_iter().enumerate() {
            assert_eq!(hit(x + 5 + dx, y + 2 + dy), Some(i * 3 + zone));
        }
    }
    assert_eq!(hit(710, 240), None);
}
