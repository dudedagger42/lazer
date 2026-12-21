#![windows_subsystem = "windows"]
mod art;
mod basilisk;
mod devices;
mod profiles;
use profiles::{Profile, Profiles};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::DRAWITEMSTRUCT, WindowsAndMessaging::*},
};

const GREEN: u32 = 0x44e744;
const PANEL: u32 = 0x242424;
const INPUT: u32 = 0x363636;
const WHITE: u32 = 0xf7f6f4;
const MUTED: u32 = 0xb6b3ac;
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
    let models = devices::scan().map_err(|e| format!("Unable to refresh device list: {e}"))?;
    list(w, 1, LB_RESETCONTENT, "");
    if models.is_empty() {
        list(w, 1, LB_ADDSTRING, "No Razer HID models found");
    }
    for d in models {
        list(w, 1, LB_ADDSTRING, &format!("{}   ({})", d.name, d.id));
    }
    Ok(())
}
fn reload(w: HWND) -> Result<(), String> {
    let db = Profiles::load()?;
    list(w, 2, LB_RESETCONTENT, "");
    for p in db.items() {
        list(w, 2, LB_ADDSTRING, &p.name);
    }
    Ok(())
}
fn command(w: HWND, id: i32) -> Result<(), String> {
    match id {
        13 | 14 => {
            tab(w, id == 14);
            return Ok(());
        }
        15..=19 => {
            set(w, 4, PRESETS[(id - 15) as usize]);
            return Ok(());
        }
        20..=25 => {
            set(w, 6, SWATCHES[(id - 20) as usize]);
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
                .get(i)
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
                    db.delete(&p.name)?;
                    reload(w)?;
                    set(w, 10, "Profile deleted.");
                }
            } else {
                set(w, 3, &p.name);
                set(w, 4, &p.dpi.to_string());
                set(w, 5, &p.brightness.to_string());
                set(w, 6, &p.color);
                set(
                    w,
                    10,
                    "Editing a saved profile. Change its name to save a copy.",
                );
            }
        }
        8 => {
            let p = Profile {
                name: field(w, 3).trim().into(),
                dpi: field(w, 4)
                    .parse()
                    .map_err(|_| "Enter a whole number for DPI.")?,
                brightness: field(w, 5)
                    .parse()
                    .map_err(|_| "Enter brightness from 0 to 100.")?,
                color: field(w, 6),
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
fn label(dc: HDC, x: i32, y: i32, size: i32, color: u32, s: &str) {
    unsafe {
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            if size > 19 { 650 } else { 500 },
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
const SIDEBAR: u32 = 0x1c1c1c;
const BG: u32 = 0x141414;
fn lighting(w: HWND) -> bool {
    unsafe { GetWindowLongPtrW(w, GWLP_USERDATA) != 0 }
}
fn tab(w: HWND, light: bool) {
    unsafe {
        SetWindowLongPtrW(w, GWLP_USERDATA, light as isize);
        for id in [
            4, 5, 6, 11, 12, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27,
        ] {
            let visible = matches!(id, 5 | 6 | 20..=25) == light;
            ShowWindow(GetDlgItem(w, id), if visible { SW_SHOWNA } else { SW_HIDE });
        }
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
fn preview(w: HWND) -> u32 {
    let c = rgb(&field(w, 6)).unwrap_or(0);
    let amount = field(w, 5).parse::<u32>().unwrap_or(0).min(100);
    [0, 8, 16]
        .into_iter()
        .fold(0, |out, n| out | ((((c >> n) & 255) * amount / 100) << n))
}
fn paint(w: HWND) {
    unsafe {
        let mut ps = std::mem::zeroed();
        let dc = BeginPaint(w, &mut ps);
        let light = lighting(w);
        block(dc, 0, 0, 1000, 648, BG);
        block(dc, 0, 0, 1000, 54, GREEN);
        block(dc, 0, 54, 252, 544, SIDEBAR);
        label(dc, 24, 10, 26, BG, "L A Z E R");
        label(dc, 836, 18, 13, BG, "LOCAL   /   V0.3");
        label(dc, 20, 83, 14, GREEN, "MY DEVICES");
        label(dc, 20, 367, 14, GREEN, "SAVED PROFILES");
        label(dc, 282, 75, 25, WHITE, "Basilisk V3 Pro");
        label(
            dc,
            282,
            111,
            14,
            MUTED,
            "HYPERSPEED     /     WIRELESS RECEIVER",
        );
        block(dc, 280, 150, 692, 297, PANEL);
        block(dc, 493, 174, 1, 248, INPUT);
        art::mouse(dc, 302, 182, if light { preview(w) } else { GREEN });
        if light {
            label(dc, 524, 175, 20, GREEN, "LIGHTING PREVIEW");
            label(
                dc,
                524,
                212,
                15,
                MUTED,
                "Local preview only. The mouse lighting stays unchanged.",
            );
            label(dc, 524, 256, 13, MUTED, "HEX COLOR");
            label(dc, 743, 256, 13, MUTED, "BRIGHTNESS  %");
            label(dc, 524, 342, 13, MUTED, "QUICK COLORS");
        } else {
            label(dc, 524, 175, 20, GREEN, "SENSITIVITY");
            label(
                dc,
                524,
                212,
                15,
                MUTED,
                "DPI for both axes   /   100 to 30,000 in steps of 50",
            );
            label(dc, 745, 260, 15, WHITE, "DPI");
            label(dc, 524, 310, 13, MUTED, "QUICK PRESETS");
            label(dc, 524, 401, 13, MUTED, "Applies immediately");
        }
        block(dc, 280, 465, 692, 108, PANEL);
        label(dc, 306, 480, 14, GREEN, "LOCAL PROFILE");
        label(
            dc,
            306,
            543,
            13,
            MUTED,
            "Save with a new name to keep a copy. Saving does not change the mouse.",
        );
        block(dc, 0, 598, 1000, 1, INPUT);
        block(dc, 22, 621, 7, 7, GREEN);
        EndPaint(w, &ps);
    }
}
fn draw_control(w: HWND, item: &DRAWITEMSTRUCT) {
    let dc = item.hDC;
    let r = item.rcItem;
    let id = item.CtlID;
    let pressed = item.itemState & 1 != 0;
    if id == 1 {
        fill(dc, r, if pressed { INPUT } else { SIDEBAR });
        if item.itemID == u32::MAX {
            return;
        }
        let i = item.itemID as usize;
        unsafe {
            let len = SendMessageW(item.hwndItem, LB_GETTEXTLEN, i, 0);
            if !(0..=1024).contains(&len) {
                return;
            }
            let mut text = vec![0u16; len as usize + 1];
            SendMessageW(item.hwndItem, LB_GETTEXT, i, text.as_mut_ptr() as isize);
            let name = String::from_utf16_lossy(&text[..len as usize]);
            let (name, pid) = name.split_once("   (").unwrap_or((&name, ""));
            let live = pid == "1532:00ab)";
            let c = if live { GREEN } else { MUTED };
            block(dc, 8, r.top + 11, 3, 30, c);
            label(
                dc,
                21,
                r.top + 5,
                16,
                WHITE,
                name.trim_start_matches("Razer "),
            );
            if !pid.is_empty() {
                label(
                    dc,
                    21,
                    r.top + 28,
                    12,
                    c,
                    if live {
                        "HYPERSPEED   /   DPI"
                    } else {
                        pid.trim_end_matches(')')
                    },
                );
            }
        }
        return;
    }
    let text = field(w, id as i32);
    let nav = matches!(id, 13 | 14);
    let chosen = if nav {
        (id == 14) == lighting(w)
    } else {
        (15..=19).contains(&id) && text == field(w, 4)
    };
    let primary = id == 12 || chosen;
    let swatch = (20..=25).contains(&id);
    let bg = if pressed {
        0x82b082
    } else if nav && chosen {
        0x35bd35
    } else if primary || nav {
        GREEN
    } else {
        INPUT
    };
    fill(dc, r, bg);
    if swatch {
        if text.eq_ignore_ascii_case(&field(w, 6)) {
            fill(dc, r, WHITE);
        }
        block(dc, 3, 3, r.right - 6, r.bottom - 6, rgb(&text).unwrap_or(0));
    } else {
        let mut buf = wide(&text);
        let mut rect = r;
        unsafe {
            let old = SelectObject(dc, SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as _);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, if primary || nav { BG } else { WHITE });
            DrawTextW(
                dc,
                buf.as_mut_ptr(),
                -1,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(dc, old);
        }
        if nav && chosen {
            block(dc, 0, 50, r.right, 4, BG);
        }
    }
    if item.itemState & 16 != 0 {
        unsafe {
            DrawFocusRect(dc, &r);
        }
    }
}
const RESCAN_TIMER: usize = 1;

// One composite device can produce a burst of Windows notifications.
// Reset the delay on each event, then stop the timer before scanning.
fn schedule_scan(w: HWND) {
    unsafe {
        if SetTimer(w, RESCAN_TIMER, 500, None) == 0 {
            set(w, 10, "Automatic refresh unavailable. Use Rescan.");
        }
    }
}
unsafe extern "system" fn proc(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    unsafe {
        match msg {
            WM_PAINT => paint(w),
            WM_DEVICECHANGE if a == DBT_DEVNODES_CHANGED as usize => {
                schedule_scan(w);
                return 1;
            }
            WM_POWERBROADCAST if a == PBT_APMRESUMEAUTOMATIC as usize => {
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
                if (4..=6).contains(&id) && a >> 16 == EN_CHANGE as usize {
                    InvalidateRect(
                        w,
                        &RECT {
                            left: 280,
                            top: 150,
                            right: 493,
                            bottom: 447,
                        },
                        0,
                    );
                    for child in 15..=25 {
                        let button = GetDlgItem(w, child);
                        if !button.is_null() {
                            InvalidateRect(button, null(), 0);
                        }
                    }
                }
                if ((id == 2 && a >> 16 == 1) || (matches!(id, 7..=9 | 11..=27) && a >> 16 == 0))
                    && let Err(e) = command(w, id)
                {
                    set(w, 10, &e);
                }
            }
            WM_DRAWITEM if b != 0 => {
                draw_control(w, &*(b as *const DRAWITEMSTRUCT));
                return 1;
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSTATIC => {
                let dc = a as HDC;
                SetTextColor(dc, WHITE);
                let c = if msg == WM_CTLCOLORLISTBOX && b as HWND == GetDlgItem(w, 1) {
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
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(w, msg, a, b),
        }
        0
    }
}
fn main() {
    unsafe {
        let class = wide("LazerDashboard");
        let h = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: h,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(BG),
            ..std::mem::zeroed()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 648,
        };
        AdjustWindowRect(&mut r, style, 0);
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
        let font = CreateFontW(
            -16,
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
            (13, 252, 0, 168, 54, "PERFORMANCE"),
            (14, 420, 0, 136, 54, "LIGHTING"),
            (1, 12, 124, 228, 224, ""),
            (7, 153, 74, 79, 32, "Rescan"),
            (2, 20, 398, 212, 112, ""),
            (9, 20, 527, 143, 33, "Delete selected"),
            (3, 306, 505, 435, 30, "Everyday"),
            (8, 766, 502, 177, 36, "Save profile"),
            (4, 574, 253, 108, 32, "1600"),
            (26, 524, 250, 40, 36, "-"),
            (27, 692, 250, 40, 36, "+"),
            (5, 743, 280, 152, 32, "75"),
            (6, 524, 280, 190, 32, "#66ED62"),
            (11, 687, 389, 116, 38, "Read DPI"),
            (12, 817, 389, 126, 38, "Apply DPI"),
            (
                10,
                43,
                613,
                930,
                30,
                "Ready. Saving a profile stores your settings locally.",
            ),
            (15, 524, 333, 75, 36, PRESETS[0]),
            (16, 610, 333, 75, 36, PRESETS[1]),
            (17, 696, 333, 75, 36, PRESETS[2]),
            (18, 782, 333, 75, 36, PRESETS[3]),
            (19, 868, 333, 75, 36, PRESETS[4]),
            (20, 524, 366, 60, 39, SWATCHES[0]),
            (21, 596, 366, 60, 39, SWATCHES[1]),
            (22, 668, 366, 60, 39, SWATCHES[2]),
            (23, 740, 366, 60, 39, SWATCHES[3]),
            (24, 812, 366, 60, 39, SWATCHES[4]),
            (25, 884, 366, 60, 39, SWATCHES[5]),
        ] {
            let (kind, flags) = match id {
                1 => (
                    "LISTBOX",
                    WS_VSCROLL
                        | (LBS_HASSTRINGS | LBS_OWNERDRAWFIXED | LBS_NOINTEGRALHEIGHT | LBS_NOSEL)
                            as u32,
                ),
                2 => (
                    "LISTBOX",
                    WS_VSCROLL | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32,
                ),
                3..=6 => ("EDIT", ES_AUTOHSCROLL as u32),
                10 => ("STATIC", 0),
                _ => ("BUTTON", BS_OWNERDRAW as u32),
            };
            let child = CreateWindowExW(
                0,
                wide(kind).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | flags | if id == 10 { 0 } else { WS_TABSTOP },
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
            SendMessageW(child, WM_SETFONT, font as usize, 1);
            if id == 1 {
                SendMessageW(child, LB_SETITEMHEIGHT, 0, 54);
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
        tab(w, false);
        for result in [refresh(w), reload(w)] {
            if let Err(e) = result {
                set(w, 10, &e);
            }
        }
        ShowWindow(w, SW_SHOW);
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(w, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        DeleteObject(font);
    }
}
#[test]
fn preview_color() {
    assert_eq!(rgb("#123456"), Some(0x563412));
    assert_eq!(rgb("#green!"), None);
}
