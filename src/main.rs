#![windows_subsystem = "windows"]
mod art;
mod canvas;
mod device_art;
mod settings;
use settings::{green, tint};
mod display;
mod editor;
mod effect_icons;
mod keep_lit;
mod power;
mod profiles;
mod scenes;
mod studio;
mod updater;
mod window;
use lazer_core::{basilisk, devices, peripheral};
use peripheral::{TARGETS, Target};

// The dashboard has a single UI thread. Preserve unsaved edits per target.
struct Draft {
    fields: [String; 6],
    vivid: bool,
}
const FIELDS: [i32; 6] = [3, 4, 5, 6, 28, 29];
thread_local! {
    static SOLID:std::cell::Cell<[bool;5]>=const{std::cell::Cell::new([false,false,false,true,true])};
    static CURRENT:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
    static DRAFTS:std::cell::RefCell<[Option<Draft>;5]>=const{std::cell::RefCell::new([const{None};5])};
}
fn solid() -> bool {
    SOLID.get()[CURRENT.get()]
}
fn set_solid(on: bool) {
    let mut flags = SOLID.get();
    flags[CURRENT.get()] = on;
    SOLID.set(flags);
}
fn target() -> Target {
    TARGETS[CURRENT.get()]
}
fn select(w: HWND, index: usize) -> Result<(), String> {
    if index >= TARGETS.len() {
        return Err("This model has no lighting controls yet.".into());
    }
    if CURRENT.get() != index {
        let old = Draft {
            fields: FIELDS.map(|id| field(w, id)),
            vivid: vivid(w),
        };
        let draft = DRAFTS
            .with_borrow_mut(|drafts| {
                drafts[CURRENT.get()] = Some(old);
                drafts[index].take()
            })
            .unwrap_or_else(|| Draft {
                fields: ["Everyday", "1600", "100", "#66ED62", "#66ED62", "#66ED62"]
                    .map(str::to_owned),
                vivid: true,
            });
        CURRENT.set(index);
        for (id, value) in FIELDS.into_iter().zip(draft.fields) {
            set(w, id, &value);
        }
        set_mode(w, draft.vivid);
        list(w, 2, LB_RESETCONTENT, "");
        tab(w, true);
        reload(w)?;
    } else {
        tab(w, true);
    }
    set(
        w,
        10,
        if index == 4 {
            "Apply lighting sends this preview to all four models. DPI stays unchanged."
        } else {
            "Edit a local profile or apply lighting to this device."
        },
    );
    Ok(())
}

use profiles::{Profile, Profiles};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::DRAWITEMSTRUCT, WindowsAndMessaging::*},
};

const PANEL: u32 = 0x24201e;
const INPUT: u32 = 0x37312e;
const WHITE: u32 = 0xfaf7f5;
const MUTED: u32 = 0xb9ada5;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn rgb(s: &str) -> Option<u32> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(u32::from_str_radix(hex, 16).ok()?.swap_bytes() >> 8)
}
// Win32 owns the child windows. All handles stay on the message-loop thread.
fn field(w: HWND, id: i32) -> String {
    unsafe {
        let mut buf = [0; 512];
        let n = GetDlgItemTextW(w, id, buf.as_mut_ptr(), 512);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}
fn set(w: HWND, id: i32, s: &str) {
    unsafe {
        SetDlgItemTextW(w, id, wide(s).as_ptr());
    }
}
fn list(w: HWND, id: i32, msg: u32, s: &str) -> isize {
    unsafe { SendDlgItemMessageW(w, id, msg, 0, wide(s).as_ptr() as isize) }
}
fn refresh(w: HWND) -> Result<(), String> {
    // LAZER_SCAN="Name|1532:pid;..." stands in for the real scan, for UI tests.
    let models = match std::env::var("LAZER_SCAN") {
        Ok(list) => list
            .split(';')
            .filter_map(|d| d.split_once('|'))
            .map(|(name, id)| devices::Device {
                name: name.into(),
                id: id.into(),
            })
            .collect(),
        Err(_) => devices::scan().map_err(|e| format!("Unable to refresh device list: {e}"))?,
    };
    list(w, 1, LB_RESETCONTENT, "");
    if models.is_empty() {
        list(w, 1, LB_ADDSTRING, "No Razer HID models found");
        unsafe {
            SendDlgItemMessageW(w, 1, LB_SETITEMDATA, 0, 5);
        }
    }
    let mut online = [false; 4];
    let mut others = Vec::new();
    for d in models {
        let row = list(w, 1, LB_ADDSTRING, &format!("{}   ({})", d.name, d.id));
        let ix = TARGETS[..4]
            .iter()
            .position(|t| format!("1532:{:04x}", t.pid) == d.id)
            .unwrap_or(5);
        if ix < 4 {
            online[ix] = true;
        } else {
            others.push((d.name.clone(), d.id.clone()));
        }
        if row >= 0 {
            unsafe {
                SendDlgItemMessageW(w, 1, LB_SETITEMDATA, row as usize, ix as isize);
            }
        }
    }
    studio::connected(w, online, others);
    Ok(())
}
fn redraw(w: HWND) {
    unsafe {
        RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}
fn reload(w: HWND) -> Result<(), String> {
    let db = Profiles::load()?;
    list(w, 2, LB_RESETCONTENT, "");
    for p in db
        .items()
        .iter()
        .filter(|p| p.target.as_deref() == target().key)
    {
        list(w, 2, LB_ADDSTRING, &p.name);
    }
    Ok(())
}
fn command(w: HWND, id: i32) -> Result<(), String> {
    if matches!(id, 13 | 14) {
        settings::hide(w);
    }
    if id == 13 || id >= 90 {
        return studio::command(w, id);
    }
    if id == 40 {
        studio::switch(w, false, false, false);
    }
    if (40..=89).contains(&id) {
        return power::command(w, id);
    }
    if power::visible() && !matches!(id, 13 | 14) {
        return Ok(());
    }

    match id {
        1 => {
            let i = list(w, 1, LB_GETCURSEL, "");
            if i < 0 {
                return Ok(());
            }
            let index = unsafe { SendDlgItemMessageW(w, 1, LB_GETITEMDATA, i as usize, 0) };
            return select(w, index as usize);
        }
        34 => return select(w, 4),
        38 => {
            keep_lit::toggle(w);
            return Ok(());
        }
        37 if matches!(target().pid, 0 | 0x029f) && solid() => {
            set_mode(w, false);
            set(w, 5, "100");
            set(w, 6, "#FF0000");
            return command(w, 30);
        }
        35 | 36 => {
            set_solid(id == 35);
            tab(w, true);
            set(
                w,
                10,
                if solid() {
                    "One color covers every zone. Select Zones to edit the other colors."
                } else {
                    "Zones use different physical layouts on each device."
                },
            );
            return Ok(());
        }
        14 if studio::last_advanced() => return studio::command(w, 91),
        14 => {
            tab(w, true);
            set(
                w,
                10,
                "Edit a device profile here or choose Advanced to build a scene.",
            );
            return Ok(());
        }
        15..=19 => {
            set(w, 4, PRESETS[(id - 15) as usize]);
            return Ok(());
        }
        20..=25 => {
            set(w, active_zone(w), SWATCHES[(id - 20) as usize]);
            return Ok(());
        }
        30 => {
            let colors = zone_colors(w)?;
            let result = peripheral::apply(target(), colors)?;
            set(w, 10, &result.message);
            if result.blade {
                keep_lit::applied(w, colors != [0; 3]);
            }
            return Ok(());
        }
        32 | 33 => {
            set_mode(w, id == 33);
            return Ok(());
        }
        31 => {
            let color = field(w, active_zone(w));
            rgb(&color).ok_or("Enter a color in #RRGGBB format.")?;
            for id in ZONES {
                set(w, id, &color);
            }
            return Ok(());
        }
        26 | 27 => {
            let dpi = field(w, 4)
                .parse::<u16>()
                .map_err(|_| "Enter a valid DPI first.")?;
            let delta = if id == 26 { -50 } else { 50 };
            set(
                w,
                4,
                &dpi.saturating_add_signed(delta)
                    .clamp(100, 30000)
                    .to_string(),
            );
            return Ok(());
        }
        _ => {}
    }
    if id == 7 {
        return refresh(w);
    }
    if id == 11 || id == 12 {
        if CURRENT.get() != 0 {
            return Err("Select the Basilisk for DPI controls.".into());
        }
        let mouse = basilisk::Basilisk::open()?;
        let (x, y) = mouse.read()?;
        if id == 11 {
            set(
                w,
                10,
                &format!("Basilisk V3 Pro   |   Current DPI   X {x}   Y {y}"),
            );
            return Ok(());
        }
        let dpi = field(w, 4)
            .parse::<u16>()
            .map_err(|_| "Enter a whole number for DPI.")?;
        basilisk::validate(dpi)?;
        if (x, y) == (dpi, dpi) {
            set(w, 10, "Basilisk already uses this DPI. No change sent.");
            return Ok(());
        }
        set(w, 10, &mouse.apply(dpi)?);
        return Ok(());
    }
    let mut db = Profiles::load()?;
    match id {
        2 | 9 => {
            let i = list(w, 2, LB_GETCURSEL, "") as usize;
            let p = db
                .items()
                .iter()
                .filter(|p| p.target.as_deref() == target().key)
                .nth(i)
                .cloned()
                .ok_or("Select a saved profile first.")?;
            if id == 9 {
                if unsafe {
                    MessageBoxW(
                        w,
                        wide(&format!("Delete {}?", p.name)).as_ptr(),
                        wide("Lazer").as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2,
                    )
                } == IDYES
                {
                    db.delete(&p.name, p.target.as_deref())?;
                    reload(w)?;
                    set(w, 10, "Profile deleted.");
                }
            } else {
                set(w, 3, &p.name);
                set(w, 4, &p.dpi.to_string());
                set_mode(w, p.vivid);
                set(w, 5, &p.brightness.to_string());
                set(w, 6, &p.color);
                set(w, 28, p.wheel.as_deref().unwrap_or(&p.color));
                set(w, 29, p.logo.as_deref().unwrap_or(&p.color));
                if matches!(target().pid, 0 | 0x029f) {
                    set_solid(p.wheel.is_none() && p.logo.is_none());
                    tab(w, true);
                }
                set(
                    w,
                    10,
                    "Editing a saved profile. Change its name to save a copy.",
                );
            }
        }
        8 => {
            let p = Profile {
                target: target().key.map(str::to_owned),
                name: field(w, 3).trim().into(),
                dpi: field(w, 4)
                    .parse()
                    .map_err(|_| "Enter a whole number for DPI.")?,
                brightness: field(w, 5)
                    .parse()
                    .map_err(|_| "Enter brightness from 0 to 100.")?,
                color: field(w, 6),
                vivid: vivid(w),
                wheel: (!solid() && field(w, 28) != field(w, 6)).then(|| field(w, 28)),
                logo: (!solid() && field(w, 29) != field(w, 6)).then(|| field(w, 29)),
            };
            db.save(p)?;
            reload(w)?;
            set(w, 10, "Saved locally. Device settings are unchanged.");
        }
        _ => {}
    }
    Ok(())
}
fn fill(dc: HDC, r: RECT, c: u32) {
    unsafe {
        let b = CreateSolidBrush(c);
        FillRect(dc, &r, b);
        DeleteObject(b);
    }
}
const LINE: u32 = 0x322e2a;

fn rounded(dc: HDC, x: i32, y: i32, width: i32, height: i32, radius: i32, color: u32) {
    unsafe {
        let pen = SelectObject(dc, GetStockObject(NULL_PEN));
        let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
        let prev = SetDCBrushColor(dc, color);
        RoundRect(
            dc,
            x,
            y,
            x + width + 1,
            y + height + 1,
            2 * radius,
            2 * radius,
        );
        SetDCBrushColor(dc, prev);
        SelectObject(dc, brush);
        SelectObject(dc, pen);
    }
}
fn card(dc: HDC, x: i32, y: i32, width: i32, height: i32) {
    rounded(dc, x, y, width, height, 16, LINE);
    rounded(dc, x + 1, y + 1, width - 2, height - 2, 15, PANEL);
}
fn label(dc: HDC, x: i32, y: i32, size: i32, color: u32, s: &str) {
    typeface(dc, x, y, size, color, s, "Segoe UI");
}
fn icon(dc: HDC, x: i32, y: i32, size: i32, color: u32, s: &str) {
    typeface(dc, x, y, size, color, s, "Segoe MDL2 Assets");
}
fn typeface(dc: HDC, x: i32, y: i32, size: i32, color: u32, s: &str, face: &str) {
    unsafe {
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            if size >= 18 || size == 12 { 600 } else { 400 },
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide(face).as_ptr(),
        );
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        let buf = wide(s);
        TextOutW(dc, x, y, buf.as_ptr(), buf.len() as i32 - 1);
        SelectObject(dc, old);
        DeleteObject(font);
    }
}
const PRESETS: [&str; 5] = ["400", "800", "1600", "3200", "6400"];
const SWATCHES: [&str; 6] = [
    "#44E744", "#00E5FF", "#367BFF", "#B564FF", "#FF3871", "#FFB32E",
];
const SIDEBAR: u32 = 0x1c1917;
const BG: u32 = 0x141210;
fn lighting(w: HWND) -> bool {
    unsafe { GetWindowLongPtrW(w, GWLP_USERDATA) & 1 != 0 }
}
fn tab(w: HWND, light: bool) {
    power::show(w, false);
    studio::switch(w, false, false, light);
    unsafe {
        SetWindowLongPtrW(
            w,
            GWLP_USERDATA,
            ((active_zone(w) as isize) << 1) | light as isize | ((vivid(w) as isize) << 8),
        );
        for id in [
            4, 5, 6, 11, 12, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
            32, 33, 35, 36, 37, 38, 40,
        ] {
            let visible = match id {
                40 => light && target().pid == 0x029f,
                37 => light && matches!(target().pid, 0 | 0x029f) && solid(),
                35 | 36 | 38 => light && matches!(target().pid, 0 | 0x029f),
                28 | 29 | 31 => light && !solid(),
                _ => matches!(id, 5 | 6 | 20..=25 | 30 | 32 | 33) == light,
            };
            ShowWindow(GetDlgItem(w, id), if visible { SW_SHOWNA } else { SW_HIDE });
        }
        set(
            w,
            30,
            if target().pid == 0 {
                "Apply to all"
            } else {
                "Apply lighting"
            },
        );
        RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}
fn block(dc: HDC, x: i32, y: i32, width: i32, height: i32, c: u32) {
    fill(
        dc,
        RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        },
        c,
    );
}
const ZONES: [i32; 3] = [28, 29, 6];
fn active_zone(w: HWND) -> i32 {
    if solid() {
        return 6;
    }
    let id = unsafe { GetWindowLongPtrW(w, GWLP_USERDATA) >> 1 & 127 } as i32;
    if ZONES.contains(&id) { id } else { 6 }
}
fn vivid(w: HWND) -> bool {
    unsafe { GetWindowLongPtrW(w, GWLP_USERDATA) & 256 != 0 }
}
fn set_mode(w: HWND, on: bool) {
    unsafe {
        let state = GetWindowLongPtrW(w, GWLP_USERDATA);
        SetWindowLongPtrW(w, GWLP_USERDATA, (state & !256) | ((on as isize) << 8));
        RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}
// Boost the strongest channel, then reduce weaker channels relative to
// that peak. Equal channels stay equal and black stays off.
fn boost(c: u32) -> u32 {
    let channels = [0, 8, 16].map(|n| (c >> n) & 255);
    let peak = channels.into_iter().max().unwrap();
    if peak == 0 {
        return 0;
    }
    channels.into_iter().enumerate().fold(0, |out, (i, v)| {
        let value = (255 * v * v + peak * peak / 2) / (peak * peak);
        out | (value << (8 * i))
    })
}
#[test]
fn vivid_preserves_black_and_primary_hues() {
    assert_eq!(boost(0), 0);
    assert_eq!(boost(0x00ff00), 0x00ff00);
    assert_eq!(boost(0x804000), 0xff4000);
    assert_eq!(boost(0xcccccc), 0xffffff);
    assert_eq!(dim(boost(0xff22aa), 0), 0);
}
fn dim(c: u32, amount: u32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .fold(0, |out, n| out | ((((c >> n) & 255) * amount / 100) << n))
}
fn zone_colors(w: HWND) -> Result<[u32; 3], String> {
    let amount = field(w, 5)
        .parse::<u32>()
        .ok()
        .filter(|n| *n <= 100)
        .ok_or("Enter brightness from 0 to 100.")?;
    let mut colors = [0; 3];
    for (i, id) in ZONES.into_iter().enumerate() {
        let c = rgb(&field(w, if solid() { 6 } else { id }))
            .ok_or("Use #RRGGBB for every lighting zone.")?;
        colors[i] = dim(if vivid(w) { boost(c) } else { c }, amount);
    }
    Ok(colors)
}
#[test]
fn channel_scaling() {
    assert_eq!(dim(0x123456, 50), 0x091a2b);
    assert_eq!(dim(0xffffff, 0), 0);
}
fn paint(w: HWND) {
    unsafe {
        let mut ps = std::mem::zeroed();
        let dc = BeginPaint(w, &mut ps);
        window::map_parent(dc);
        let light = lighting(w);
        let (dx, dy) = window::extra();
        let (width, height) = (1000 + dx, 648 + dy);
        if !studio::advanced() {
            block(dc, 0, 0, width, height, BG);
        }
        block(dc, 0, 0, width, 54, SIDEBAR);
        block(dc, 0, 54, width, 1, LINE);
        art::logo(dc, 25, 17);
        label(dc, 71, 11, 22, WHITE, "Lazer");
        icon(dc, 866 + dx, 20, 14, MUTED, "\u{e72e}");
        label(dc, 888 + dx, 17, 14, MUTED, "Local only");
        block(dc, 0, 598 + dy, width, 50, BG);
        block(dc, 0, 598 + dy, width, 1, LINE);
        icon(dc, 18, 617 + dy, 16, MUTED, "\u{e946}");
        if power::visible() {
            power::paint(dc);
            EndPaint(w, &ps);
            return;
        }
        if settings::visible() {
            settings::paint(dc);
            EndPaint(w, &ps);
            return;
        }
        if studio::home() {
            studio::paint(dc);
            EndPaint(w, &ps);
            return;
        }
        if studio::advanced() {
            let buffer = CreateCompatibleDC(dc);
            let mut bounds = RECT::default();
            GetClientRect(w, &mut bounds);
            let bitmap = CreateCompatibleBitmap(dc, bounds.right, bounds.bottom);
            if buffer.is_null() || bitmap.is_null() {
                studio::paint(dc);
            } else {
                let prev = SelectObject(buffer, bitmap);
                window::map_parent(buffer);
                block(buffer, 0, 55, width, height - 105, BG);
                studio::paint(buffer);
                BitBlt(dc, 0, 55, width, height - 105, buffer, 0, 55, SRCCOPY);
                SelectObject(buffer, prev);
            }
            DeleteObject(bitmap);
            DeleteDC(buffer);
            EndPaint(w, &ps);
            return;
        }
        // Sidebar on the left edge, full height.
        block(dc, 0, 55, 251, 543 + dy, SIDEBAR);
        block(dc, 251, 55, 1, 543 + dy, LINE);
        label(dc, 22, 78, 18, WHITE, "Devices");
        label(dc, 22, 361, 18, WHITE, "Profiles");
        // Content: the device picture gets the extra width, the controls
        // keep to the right edge of the card.
        let (ox, ex, oy) = window::spread(window::BASE);
        window::offset(dc, ox, oy);
        label(dc, 282, 75, 25, WHITE, target().name);
        label(dc, 282, 111, 14, MUTED, target().subtitle);
        card(dc, 280, 150, 692 + ex, 297);
        block(dc, 493 + ex, 174, 1, 248, INPUT);
        let colors = zone_colors(w).unwrap_or([0; 3]);
        window::offset(dc, ex / 2, 0);
        match target().pid {
            0 => {
                for (i, t) in TARGETS[..4].iter().enumerate() {
                    let y = 190 + 54 * i as i32;
                    label(dc, 305, y, 15, WHITE, t.name);
                    for (k, c) in colors.into_iter().enumerate() {
                        block(dc, 305 + 54 * k as i32, y + 24, 50, 8, c);
                    }
                }
            }
            pid => {
                // The device's picture, lit as the zones would light it.
                let (d, first, count) = match pid {
                    0x00ab => (0, 0, 3),
                    0x0226 => (1, 3, 198),
                    0x0c00 => (2, 201, 15),
                    _ => (3, 216, 96),
                };
                let mut frame = vec![0; 312];
                for i in 0..count {
                    frame[first + i] = colors[peripheral::zone(pid, i)];
                }
                crate::device_art::draw(dc, d, [292, 166, 190, 266], &frame, PANEL);
            }
        }
        window::offset(dc, ex - ex / 2, 0);
        if light {
            label(dc, 524, 166, 19, WHITE, "Static lighting");
            for (i, title) in target().zones.iter().enumerate() {
                let x = 524 + i as i32 * 144;
                if solid() {
                    if i == 2 {
                        label(dc, x, 204, 13, green(), "ALL ZONES");
                    }
                    rounded(dc, x + 6, 257, 118, 3, 1, colors[i]);
                    continue;
                }
                label(
                    dc,
                    x,
                    204,
                    13,
                    if ZONES[i] == active_zone(w) {
                        green()
                    } else {
                        MUTED
                    },
                    title,
                );
                rounded(dc, x + 6, 257, 118, 3, 1, colors[i]);
            }
            label(
                dc,
                524,
                273,
                13,
                MUTED,
                if solid() {
                    "Choose a swatch or type one #RRGGBB color."
                } else {
                    "Select a field above, then choose a color or type #RRGGBB."
                },
            );
            label(dc, 524, 355, 13, MUTED, "Brightness (%)");
            label(
                dc,
                524,
                409,
                13,
                MUTED,
                if vivid(w) {
                    "Vivid boosts saturation. Use brightness to set intensity."
                } else {
                    "Exact preserves the entered RGB values at 100%."
                },
            );
        } else {
            label(dc, 524, 175, 19, WHITE, "Sensitivity");
            label(
                dc,
                524,
                212,
                15,
                MUTED,
                "Both axes   ·   100 to 30,000 DPI in steps of 50",
            );
            label(dc, 745, 260, 15, WHITE, "DPI");
            label(dc, 524, 310, 13, MUTED, "Presets");
            label(dc, 524, 401, 13, MUTED, "Applies immediately");
        }
        if light {
            rounded(dc, 524, 372, 112, 31, 8, INPUT);
            for i in 0..3 {
                if i == 2 || !solid() {
                    rounded(dc, 524 + 144 * i, 224, 130, 31, 8, INPUT);
                }
            }
        } else {
            rounded(dc, 574, 250, 108, 36, 8, INPUT);
        }
        window::offset(dc, -ex, 0);
        card(dc, 280, 465, 692 + ex, 108);
        rounded(dc, 306, 502, 435 + ex, 36, 8, INPUT);
        label(dc, 306, 480, 14, WHITE, "Profile name");
        label(
            dc,
            306,
            543,
            13,
            MUTED,
            "Use a new name to save a copy. Profiles stay on this PC.",
        );

        EndPaint(w, &ps);
    }
}
thread_local! {static KEY_NAV:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn focus_mark(dc: HDC, item: &DRAWITEMSTRUCT) {
    if KEY_NAV.get() && item.itemState & 16 != 0 {
        let r = item.rcItem;
        rounded(
            dc,
            (r.left + r.right) / 2 - 8,
            r.bottom - 4,
            16,
            2,
            1,
            WHITE,
        );
    }
}
fn draw_control(w: HWND, item: &DRAWITEMSTRUCT) {
    let dc = item.hDC;
    let r = item.rcItem;
    let id = item.CtlID;
    let pressed = item.itemState & 1 != 0;
    if matches!(id, 1 | 2) {
        fill(dc, r, SIDEBAR);
        if item.itemID == u32::MAX {
            if id == 2 {
                label(dc, 8, 10, 14, MUTED, "No saved profiles yet");
            }
            return;
        }
        let i = item.itemID as usize;
        let name = unsafe {
            let len = SendMessageW(item.hwndItem, LB_GETTEXTLEN, i, 0);
            if !(0..=1024).contains(&len) {
                return;
            }
            let mut buf = vec![0u16; len as usize + 1];
            SendMessageW(item.hwndItem, LB_GETTEXT, i, buf.as_mut_ptr() as isize);
            String::from_utf16_lossy(&buf[..len as usize])
        };
        let active = if id == 1 {
            item.itemData == CURRENT.get()
        } else {
            pressed
        };
        if active {
            rounded(dc, 0, r.top + 2, r.right, r.bottom - r.top - 4, 10, tint());
        }
        let color = if active { green() } else { MUTED };
        if id == 2 {
            icon(dc, 10, r.top + 10, 15, color, "\u{e8b7}");
            label(dc, 35, r.top + 6, 15, WHITE, &name);
        } else {
            let (name, pid) = name.split_once("   (").unwrap_or((&name, ""));
            let (glyph, kind) = match item.itemData {
                0 => ("\u{e962}", "Mouse"),
                1 => ("\u{e765}", "Keyboard"),
                2 => ("\u{efa5}", "Mouse mat"),
                3 => ("\u{e7f8}", "Laptop"),
                _ => ("\u{e88e}", pid.trim_end_matches(')')),
            };
            icon(dc, 12, r.top + 17, 20, color, glyph);
            label(
                dc,
                46,
                r.top + 6,
                15,
                WHITE,
                name.trim_start_matches("Razer "),
            );
            label(dc, 46, r.top + 27, 13, color, kind);
        }
        focus_mark(dc, item);
        return;
    }
    if settings::draw(dc, id as i32, r, pressed) {
        return;
    }
    if studio::draw(item) {
        return;
    }
    let text = field(w, id as i32);
    let nav = matches!(id, 13 | 14 | 162);
    let chosen = if (150..=163).contains(&id) {
        settings::chosen(id as i32)
    } else if id == 90 {
        !studio::advanced()
    } else if id == 91 {
        studio::advanced()
    } else if id >= 40 {
        power::chosen(id)
    } else if id == 38 {
        keep_lit::enabled()
    } else if matches!(id, 35 | 36) {
        (id == 35) == solid()
    } else if id == 34 {
        CURRENT.get() == 4
    } else if matches!(id, 32 | 33) {
        (id == 33) == vivid(w)
    } else if nav {
        !settings::visible()
            && (id == 14)
                == (!power::visible() && !studio::home() && (studio::advanced() || lighting(w)))
    } else {
        (15..=19).contains(&id) && text == field(w, 4)
    };
    let disabled = item.itemState & 4 != 0;
    let primary = !disabled && matches!(id, 12 | 30 | 44 | 53 | 66 | 127);
    let swatch = (20..=25).contains(&id) || (152..=157).contains(&id);
    let surface = match id {
        7 | 9 | 13 | 14 | 90 | 91 | 104 | 111 | 119..=122 | 124..=126 | 129 | 150 | 162 => SIDEBAR,
        34 | 38 | 40 | 41 | 54..=56 | 96 | 97 | 128 => BG,
        _ => PANEL,
    };
    fill(dc, r, surface);
    let width = r.right;
    let height = r.bottom;
    if matches!(id, 68 | 76) {
        rounded(dc, 1, 1, 53, 28, 14, if chosen { green() } else { INPUT });
        rounded(
            dc,
            if chosen { 28 } else { 5 },
            5,
            20,
            20,
            10,
            if chosen { BG } else { WHITE },
        );
        focus_mark(dc, item);
        return;
    }
    if swatch {
        let marked = if id >= 152 {
            chosen
        } else {
            text.eq_ignore_ascii_case(&field(w, active_zone(w)))
        };
        if marked || pressed {
            rounded(dc, 0, 0, width, height, 12, WHITE);
            rounded(dc, 2, 2, width - 4, height - 4, 10, PANEL);
        }
        rounded(dc, 4, 4, width - 8, height - 8, 8, rgb(&text).unwrap_or(0));
    } else {
        if nav {
            if chosen || pressed {
                rounded(dc, 6, 9, width - 12, 36, 10, tint());
            }
        } else {
            let bg = if pressed {
                settings::shade(0.66)
            } else if primary {
                green()
            } else if chosen {
                tint()
            } else {
                INPUT
            };
            rounded(
                dc,
                0,
                0,
                width,
                height,
                9,
                if chosen { settings::shade(0.5) } else { bg },
            );
            rounded(dc, 1, 1, width - 2, height - 2, 8, bg);
        }
        let mut buf = wide(&text);
        let mut rect = r;
        if (59..=61).contains(&id) {
            let glyph = match id {
                59 => "\u{e708}",
                60 => "\u{e9d9}",
                _ => "\u{e945}",
            };
            icon(
                dc,
                width / 2 - 14,
                16,
                28,
                if chosen { green() } else { MUTED },
                glyph,
            );
            rect.top = 39;
        }
        unsafe {
            let old = SelectObject(dc, SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as _);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(
                dc,
                if disabled {
                    MUTED
                } else if primary {
                    BG
                } else if chosen {
                    green()
                } else if nav {
                    MUTED
                } else {
                    WHITE
                },
            );
            DrawTextW(
                dc,
                buf.as_mut_ptr(),
                -1,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(dc, old);
        }
    }
    focus_mark(dc, item);
}
const RESCAN_TIMER: usize = 1;

// One composite device can produce a burst of Windows notifications.
// Reset the delay on each event, then stop the timer before scanning.
fn schedule_scan(w: HWND) {
    unsafe {
        if SetTimer(w, RESCAN_TIMER, 500, None) == 0 {
            set(w, 10, "Automatic refresh unavailable. Press F5 to rescan.");
        }
    }
}
unsafe extern "system" fn proc(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    unsafe {
        match msg {
            WM_DPICHANGED if b != 0 => {
                let rect = &*(b as *const RECT);
                SetWindowPos(
                    w,
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                window::resize(w);
                return 0;
            }
            WM_GETMINMAXINFO => {
                window::min_size(b);
                return 0;
            }
            WM_SIZE if a != SIZE_MINIMIZED as usize => {
                window::resize(w);
                return 0;
            }
            WM_KEYDOWN if a == 0x7a || (a == 27 && window::fullscreen()) => {
                if b & (1 << 30) == 0 {
                    window::toggle(w);
                }
                return 0;
            }
            WM_PAINT => paint(w),
            updater::MSG => updater::done(w, settings::UPDATES),
            WM_TIMER if a == display::TIMER => display::tick(w),
            WM_MOUSEWHEEL if studio::advanced() => {
                let mut pt = POINT {
                    x: b as i16 as i32,
                    y: (b >> 16) as i16 as i32,
                };
                if ScreenToClient(w, &mut pt) != 0 {
                    studio::wheel(w, window::logical(pt), (a >> 16) as i16 as i32);
                }
                return 0;
            }
            WM_TIMER if a == studio::TIMER => studio::tick(w),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONUP
            | WM_CAPTURECHANGED
                if studio::advanced() =>
            {
                studio::pointer(w, msg, window::lparam(b))
            }
            WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP
                if power::slider(w, msg, window::lparam(b)) =>
            {
                return 0;
            }
            WM_TIMER if a == power::TIMER => {
                studio::stop(w);
                power::tick(w)
            }
            WM_POWERBROADCAST if a == PBT_APMPOWERSTATUSCHANGE as usize => {
                if power::needs_controller() {
                    studio::stop(w);
                }
                power::power_changed(w);
                display::power_changed(w);
                return 1;
            }
            WM_ENDSESSION if a != 0 => {
                studio::stop(w);
                display::close(w);
                power::stop_boost(w)
            }
            WM_TIMER if a == keep_lit::TIMER => {
                if !studio::live() {
                    keep_lit::tick(w);
                }
            }
            WM_WTSSESSION_CHANGE => {
                studio::stop(w);
                keep_lit::session(w, a as u32)
            }
            WM_POWERBROADCAST if a == PBT_POWERSETTINGCHANGE as usize && b != 0 => {
                keep_lit::display(w, b);
                return 1;
            }
            WM_POWERBROADCAST if a == PBT_APMSUSPEND as usize => {
                studio::stop(w);
                power::stop_boost(w);
                keep_lit::suspend(w, true);
                return 1;
            }
            WM_DEVICECHANGE if a == DBT_DEVNODES_CHANGED as usize => {
                schedule_scan(w);
                return 1;
            }
            WM_POWERBROADCAST if a == PBT_APMRESUMEAUTOMATIC as usize => {
                keep_lit::suspend(w, false);
                schedule_scan(w);
                return 1;
            }
            WM_TIMER if a == RESCAN_TIMER => {
                KillTimer(w, RESCAN_TIMER);
                if let Err(e) = refresh(w) {
                    set(w, 10, &e);
                }
            }
            WM_COMMAND => {
                let id = (a & 65535) as i32;
                if let Some(result) = settings::command(w, id, (a >> 16) as u32) {
                    if let Err(e) = result {
                        set(w, 10, &e);
                    }
                    return 0;
                }
                if id == 118 && a >> 16 == EN_CHANGE as usize {
                    studio::edit(w);
                }
                let focus = ZONES.contains(&id) && a >> 16 == EN_SETFOCUS as usize;
                if focus {
                    SetWindowLongPtrW(
                        w,
                        GWLP_USERDATA,
                        ((id as isize) << 1) | lighting(w) as isize | ((vivid(w) as isize) << 8),
                    );
                }
                if focus || (matches!(id, 4..=6 | 28 | 29) && a >> 16 == EN_CHANGE as usize) {
                    let (ox, ex, oy) = window::spread(window::BASE);
                    InvalidateRect(
                        w,
                        &window::physical_rect(RECT {
                            left: 280 + ox,
                            top: 150 + oy,
                            right: 972 + ox + ex,
                            bottom: 447 + oy,
                        }),
                        0,
                    );
                    for child in 15..=25 {
                        let button = GetDlgItem(w, child);
                        if !button.is_null() {
                            InvalidateRect(button, null(), 0);
                        }
                    }
                }
                if ((matches!(id, 1 | 2) && a >> 16 == 1)
                    || (matches!(id, 7..=9 | 11..=38|40..=89|90..=117|119..=122|124..=148)
                        && a >> 16 == 0))
                    && let Err(e) = command(w, id)
                {
                    set(w, 10, &e);
                }
            }
            WM_DRAWITEM if b != 0 => {
                let mut item = *(b as *const DRAWITEMSTRUCT);
                // Draw off-screen and copy once, so animated cards never
                // show half-drawn on screen.
                let screen_dc = item.hDC;
                let r = item.rcItem;
                let (bw, bh) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
                let mem = CreateCompatibleDC(screen_dc);
                let bmp = CreateCompatibleBitmap(screen_dc, bw, bh);
                let old_bmp = SelectObject(mem, bmp);
                SetViewportOrgEx(mem, -r.left, -r.top, null_mut());
                item.hDC = mem;
                let saved = SaveDC(item.hDC);
                // Fill the exact physical bounds first. DPI rounding can otherwise
                // leave a one-pixel strip of the native button background.
                let bg = match item.CtlID {
                    1
                    | 2
                    | 7
                    | 9
                    | 13
                    | 14
                    | 90
                    | 91
                    | 104
                    | 111
                    | 119..=122
                    | 124..=126
                    | 129
                    | 150
                    | 162 => SIDEBAR,
                    163 => tint(),
                    34 | 38 | 40 | 41 | 54..=56 | 92..=97 => BG,
                    _ => PANEL,
                };
                fill(item.hDC, item.rcItem, bg);
                window::map(item.hDC);
                item.rcItem = window::logical_rect(item.rcItem);
                draw_control(w, &item);
                RestoreDC(item.hDC, saved);
                BitBlt(
                    screen_dc, r.left, r.top, bw, bh, mem, r.left, r.top, SRCCOPY,
                );
                SelectObject(mem, old_bmp);
                DeleteObject(bmp);
                DeleteDC(mem);
                return 1;
            }
            // Owner-drawn buttons erase with this brush before WM_DRAWITEM.
            // The default is the light system button face, which flashed
            // white boxes whenever a page switch showed its buttons. Every
            // owner-drawn button fills its whole rectangle itself, so erase
            // nothing here.
            WM_CTLCOLORBTN => return GetStockObject(NULL_BRUSH) as isize,
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSTATIC => {
                let dc = a as HDC;
                SetTextColor(dc, WHITE);
                let c = if msg == WM_CTLCOLORLISTBOX {
                    SIDEBAR
                } else if msg == WM_CTLCOLORSTATIC {
                    BG
                } else {
                    INPUT
                };
                SetBkColor(dc, c);
                SetDCBrushColor(dc, c);
                return GetStockObject(DC_BRUSH) as isize;
            }
            WM_DESTROY => {
                studio::stop(w);
                studio::save_session();
                display::close(w);
                power::stop_boost(w);
                keep_lit::close(w);
                updater::relaunch();
                PostQuitMessage(0)
            }
            _ => return DefWindowProcW(w, msg, a, b),
        }
        0
    }
}
fn main() {
    unsafe {
        use windows_sys::Win32::UI::HiDpi::*;
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        updater::cleanup();
        let class = wide("LazerDashboard");
        let h = GetModuleHandleW(null());
        // Icon resource 1 comes from lazer.rc (assets/lazer.ico).
        let icon = |cx, cy| LoadImageW(h, 1 as _, IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR);
        let big_icon = icon(GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON));
        let small_icon = icon(GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hIcon: big_icon as _,
            hInstance: h,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(BG),
            ..std::mem::zeroed()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 648,
        };
        let dpi = GetDpiForSystem().clamp(96, 144);
        r.right = r.right * dpi as i32 / 96;
        r.bottom = r.bottom * dpi as i32 / 96;
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
        let w = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Lazer").as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            r.right - r.left,
            r.bottom - r.top,
            null_mut(),
            null_mut(),
            h,
            null(),
        );
        assert!(!w.is_null());
        SendMessageW(w, WM_SETICON, ICON_BIG as _, big_icon as _);
        SendMessageW(w, WM_SETICON, ICON_SMALL as _, small_icon as _);
        // Older Windows builds can ignore dark caption requests.
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
        };
        let dark = 1i32;
        DwmSetWindowAttribute(
            w,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark as *const i32).cast(),
            size_of_val(&dark) as u32,
        );
        let font = CreateFontW(
            -15,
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
            wide("Segoe UI").as_ptr(),
        );
        for (id, x, y, width, height, text) in [
            (40, 482, 81, 84, 40, "Power"),
            (41, 851, 82, 113, 38, "Refresh"),
            (54, 224, 82, 142, 38, "Performance"),
            (55, 374, 82, 110, 38, "Battery"),
            (56, 492, 82, 110, 38, "Display"),
            (59, 60, 262, 156, 90, "Silent"),
            (60, 226, 262, 156, 90, "Balanced"),
            (61, 392, 262, 156, 90, "Boost"),
            (66, 394, 510, 154, 40, "Apply mode"),
            (42, 620, 355, 82, 40, "Auto"),
            (77, 834, 355, 106, 40, "Max fan"),
            (43, 710, 355, 116, 40, "5 min boost"),
            (44, 786, 510, 154, 40, "Apply fans"),
            (68, 345, 203, 55, 30, "Charge limit"),
            (45, 90, 306, 115, 40, "Limit"),
            (53, 754, 487, 156, 42, "Apply limit"),
            (13, 268, 0, 137, 54, "Devices"),
            (38, 574, 81, 198, 40, "Keep Blade lit: Off"),
            (34, 786, 81, 186, 40, "All supported"),
            (35, 524, 214, 130, 36, "One color"),
            (36, 668, 214, 130, 36, "Zones"),
            (14, 405, 0, 126, 54, "Lighting"),
            (1, 12, 124, 228, 224, ""),
            (7, 153, 74, 79, 32, "Rescan"),
            (2, 20, 398, 212, 112, ""),
            (9, 20, 527, 143, 33, "Delete selected"),
            (3, 308, 510, 431, 20, "Everyday"),
            (8, 766, 502, 177, 36, "Save profile"),
            (4, 576, 258, 104, 20, "1600"),
            (26, 524, 250, 40, 36, "-"),
            (27, 692, 250, 40, 36, "+"),
            (5, 526, 377, 108, 20, "100"),
            (32, 758, 160, 88, 34, "Exact"),
            (33, 852, 160, 90, 34, "Vivid"),
            (28, 526, 229, 126, 20, "#66ED62"),
            (29, 670, 229, 126, 20, "#66ED62"),
            (31, 661, 364, 116, 38, "Copy to all"),
            (37, 661, 364, 116, 38, "Test red"),
            (30, 789, 364, 153, 38, "Apply lighting"),
            (6, 814, 229, 126, 20, "#66ED62"),
            (11, 687, 389, 116, 38, "Read DPI"),
            (12, 817, 389, 126, 38, "Apply DPI"),
            (10, 43, 613, 930, 30, "Ready"),
            (15, 524, 333, 75, 36, PRESETS[0]),
            (16, 610, 333, 75, 36, PRESETS[1]),
            (17, 696, 333, 75, 36, PRESETS[2]),
            (18, 782, 333, 75, 36, PRESETS[3]),
            (19, 868, 333, 75, 36, PRESETS[4]),
            (20, 524, 299, 60, 39, SWATCHES[0]),
            (21, 596, 299, 60, 39, SWATCHES[1]),
            (22, 668, 299, 60, 39, SWATCHES[2]),
            (23, 740, 299, 60, 39, SWATCHES[3]),
            (24, 812, 299, 60, 39, SWATCHES[4]),
            (25, 884, 299, 60, 39, SWATCHES[5]),
        ]
        .into_iter()
        .chain(display::CONTROLS.iter().copied())
        .chain(studio::controls())
        .chain(settings::controls())
        {
            let (kind, flags) = match id {
                1 => (
                    "LISTBOX",
                    WS_VSCROLL
                        | (LBS_HASSTRINGS | LBS_OWNERDRAWFIXED | LBS_NOINTEGRALHEIGHT | LBS_NOTIFY)
                            as u32,
                ),
                2 => (
                    "LISTBOX",
                    WS_VSCROLL
                        | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_HASSTRINGS | LBS_OWNERDRAWFIXED)
                            as u32,
                ),
                3..=6 | 28 | 29 | 118 | 123 | 151 => ("EDIT", ES_AUTOHSCROLL as u32),
                10 => ("STATIC", 0),
                _ => ("BUTTON", BS_OWNERDRAW as u32),
            };
            let child = CreateWindowExW(
                0,
                wide(kind).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD
                    | (if id >= 41 { 0 } else { WS_VISIBLE })
                    | flags
                    | if id == 10 { 0 } else { WS_TABSTOP },
                x,
                y,
                width,
                height,
                w,
                id as HMENU,
                h,
                null(),
            );
            assert!(!child.is_null());
            window::record(child, id, x, y, width, height);
            SendMessageW(child, WM_SETFONT, font as usize, 1);
            if matches!(id, 1 | 2) {
                SendMessageW(child, LB_SETITEMHEIGHT, 0, if id == 1 { 54 } else { 36 });
            }
            if kind == "EDIT" {
                SendMessageW(
                    child,
                    windows_sys::Win32::UI::Controls::EM_SETMARGINS,
                    3,
                    8 | (8 << 16),
                );
                SendMessageW(
                    child,
                    windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                    128,
                    0,
                );
            }
        }
        window::resize(w);
        settings::init(w);
        studio::restore();
        keep_lit::init(w);
        set_mode(w, true);
        tab(w, false);
        for result in [refresh(w), reload(w)] {
            if let Err(e) = result {
                set(w, 10, &e);
            }
        }
        let _ = studio::command(w, 13);
        ShowWindow(w, SW_SHOW);
        display::start(w);
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if matches!(msg.message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_KEYDOWN) {
                let keys = msg.message == WM_KEYDOWN;
                if KEY_NAV.replace(keys) != keys {
                    RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
                }
            }
            // F5 rescans devices; Lazer also rescans on plug and unplug.
            if msg.message == WM_KEYDOWN && msg.wParam == 0x74 {
                if msg.lParam & (1 << 30) == 0 {
                    SendMessageW(w, WM_COMMAND, 96, 0);
                }
                continue;
            }
            if msg.message == WM_KEYDOWN
                && (msg.wParam == 0x7a || (msg.wParam == 27 && window::fullscreen()))
            {
                if msg.lParam & (1 << 30) == 0 {
                    window::toggle(w);
                }
                continue;
            }
            if IsDialogMessageW(w, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        window::cleanup();
        DeleteObject(font);
    }
}
#[test]
fn preview_color() {
    assert_eq!(rgb("#123456"), Some(0x563412));
    assert_eq!(rgb("#green!"), None);
}
