#![windows_subsystem = "windows"]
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

const GREEN: u32 = 0x62ed66;
const PANEL: u32 = 0x21201e;
const INPUT: u32 = 0x32302e;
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
        let prompt = format!(
            "Basilisk V3 Pro (HyperSpeed)\nCurrent DPI: X {x}, Y {y}\n\nTemporarily set both axes to {dpi} DPI?\nThis changes pointer sensitivity immediately."
        );
        if unsafe {
            MessageBoxW(
                w,
                wide(&prompt).as_ptr(),
                wide("Apply DPI").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2,
            )
        } == IDYES
        {
            set(w, 10, &mouse.apply(dpi)?);
        } else {
            set(w, 10, "DPI change canceled.");
        }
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
fn paint(w: HWND) {
    unsafe {
        let mut ps = std::mem::zeroed();
        let dc = BeginPaint(w, &mut ps);
        for (left, top, right, bottom, c) in [
            (0, 0, 860, 3, GREEN),
            (24, 88, 364, 524, PANEL),
            (380, 88, 836, 524, PANEL),
            (658, 352, 804, 388, rgb(&field(w, 6)).unwrap_or(INPUT)),
        ] {
            fill(
                dc,
                RECT {
                    left,
                    top,
                    right,
                    bottom,
                },
                c,
            );
        }
        label(dc, 26, 22, 30, GREEN, "L A Z E R");
        label(dc, 194, 34, 15, WHITE, "DASHBOARD");
        label(dc, 700, 34, 14, MUTED, "PREVIEW  /  0.2");
        label(dc, 46, 109, 20, WHITE, "Detected models");
        label(dc, 46, 285, 20, WHITE, "Saved profiles");
        label(dc, 410, 112, 26, WHITE, "Profile editor");
        label(
            dc,
            410,
            153,
            15,
            MUTED,
            "Live DPI: Basilisk V3 Pro dongle only. Lighting is local.",
        );
        for (x, y, t) in [
            (410, 197, "PROFILE NAME"),
            (410, 264, "DPI"),
            (620, 264, "BRIGHTNESS  %"),
            (410, 331, "LIGHTING COLOR"),
            (658, 331, "COLOR PREVIEW"),
        ] {
            label(dc, x, y, 13, MUTED, t);
        }
        label(
            dc,
            410,
            405,
            14,
            MUTED,
            "Saving under an existing name replaces that preset.",
        );
        EndPaint(w, &ps);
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
                if id == 6 && a >> 16 == EN_CHANGE as usize {
                    InvalidateRect(
                        w,
                        &RECT {
                            left: 658,
                            top: 352,
                            right: 804,
                            bottom: 388,
                        },
                        0,
                    );
                }
                if ((id == 2 && a >> 16 == 1) || (matches!(id, 7..=9 | 11 | 12) && a >> 16 == 0))
                    && let Err(e) = command(w, id)
                {
                    set(w, 10, &e);
                }
            }
            WM_DRAWITEM if b != 0 => {
                let item = &*(b as *const DRAWITEMSTRUCT);
                let primary = item.CtlID == 8;
                fill(
                    item.hDC,
                    item.rcItem,
                    if item.itemState & 1 != 0 {
                        0x80a080
                    } else if primary {
                        GREEN
                    } else {
                        INPUT
                    },
                );
                label(
                    item.hDC,
                    12,
                    7,
                    15,
                    if primary { 0x111111 } else { WHITE },
                    &field(w, item.CtlID as i32),
                );
                if item.itemState & 16 != 0 {
                    DrawFocusRect(item.hDC, &item.rcItem);
                }
                return 1;
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSTATIC => {
                let dc = a as HDC;
                SetTextColor(dc, WHITE);
                let c = if msg == WM_CTLCOLORSTATIC {
                    0x151413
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
            hbrBackground: CreateSolidBrush(0x151413),
            ..std::mem::zeroed()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 860,
            bottom: 580,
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
            (1, 46, 154, 296, 108, ""),
            (7, 249, 104, 93, 34, "Rescan"),
            (2, 46, 325, 296, 121, ""),
            (9, 46, 462, 153, 36, "Delete selected"),
            (3, 410, 218, 394, 32, "Everyday"),
            (4, 410, 285, 183, 32, "1600"),
            (5, 620, 285, 184, 32, "75"),
            (6, 410, 352, 220, 36, "#66ED62"),
            (8, 410, 453, 126, 38, "Save profile"),
            (11, 548, 453, 116, 38, "Read DPI"),
            (12, 676, 453, 128, 38, "Apply DPI"),
            (
                10,
                26,
                539,
                810,
                38,
                "Create your first preset or select a saved profile.",
            ),
        ] {
            let (kind, flags) = match id {
                1 | 2 => (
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
            if kind == "EDIT" {
                SendMessageW(
                    child,
                    windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                    128,
                    0,
                );
            }
        }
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
