//! Settings page (gear in the header): accent colour, the Macros tab switch,
//! backup of everything Lazer stores, and updates. Also the notice on the
//! Devices page, which stays closed once its X is pressed. Settings live in
//! `%LOCALAPPDATA%\Lazer\settings.json`, next to the profiles and scenes.
use crate::{BG, INPUT, MUTED, WHITE, card, field, icon, label, rgb, rounded, set, wide};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const DEFAULT_ACCENT: u32 = 0x97eb65;
static ACCENT: AtomicU32 = AtomicU32::new(DEFAULT_ACCENT);
/// The accent colour (COLORREF).
pub fn green() -> u32 {
    ACCENT.load(Ordering::Relaxed)
}
/// The accent mixed into the page background: `t` = 1 is the accent itself.
pub fn shade(t: f32) -> u32 {
    let (a, b) = (green().to_le_bytes(), BG.to_le_bytes());
    let mix = |i: usize| (a[i] as f32 * t + b[i] as f32 * (1. - t)).round() as u32;
    mix(0) | mix(1) << 8 | mix(2) << 16
}
/// Background of chosen tabs, layers and toggles.
pub fn tint() -> u32 {
    shade(0.18)
}

// Control ids. 150 and 162 sit in the header, 163 on the Devices page.
pub const GEAR: i32 = 150;
const HEX: i32 = 151;
const SWATCH: std::ops::RangeInclusive<i32> = 152..=157;
const MACROS: i32 = 158;
const EXPORT: i32 = 159;
const IMPORT: i32 = 160;
pub const UPDATES: i32 = 161;
pub const MACROS_TAB: i32 = 162;
pub const CLOSE_NOTICE: i32 = 163;
/// "Device missing?" support report, bottom-right of the Devices page.
pub const REPORT: i32 = 164;
/// Accent presets; the first is the default.
const ACCENTS: [&str; 6] = [
    "#65EB97", "#44D62C", "#00E5FF", "#367BFF", "#B564FF", "#FFB32E",
];
/// Shown on the Devices page until closed. Change the id to show a new one.
const NOTICE: (&str, &str) = (
    "2026-12-pictures",
    "New: real device pictures, and the studio selects single LEDs. Settings has the accent colour.",
);

pub fn controls() -> Vec<(i32, i32, i32, i32, i32, &'static str)> {
    let mut v = vec![
        (GEAR, 958, 10, 34, 34, "Settings"),
        (MACROS_TAB, 531, 0, 120, 54, "Macros"),
        (CLOSE_NOTICE, 932, 77, 28, 28, "Close"),
        (REPORT, 744, 548, 220, 36, "Device missing? Get a report"),
        (HEX, 72, 270, 110, 20, "#65EB97"),
        (MACROS, 536, 264, 220, 40, "Show Macros tab: Off"),
        (EXPORT, 60, 484, 150, 40, "Export..."),
        (IMPORT, 222, 484, 150, 40, "Import..."),
        (UPDATES, 536, 484, 200, 40, "Check for updates"),
    ];
    for (i, id) in SWATCH.enumerate() {
        v.push((id, 58 + i as i32 * 64, 312, 56, 40, ACCENTS[i]));
    }
    v
}
/// Where a settings control moves in a larger window, as `window::place` takes it.
pub fn place(id: i32) -> Option<(i32, i32, i32, i32)> {
    use crate::window::{GRID, POWER, extra, spread};
    let (dx, _) = extra();
    Some(match id {
        GEAR => (dx, 0, 0, 0),
        MACROS_TAB => (dx / 2, 0, 0, 0),
        CLOSE_NOTICE => {
            let (ox, ex, oy) = spread(GRID);
            (ox + ex, 0, oy, 0)
        }
        REPORT => {
            let (ox, ex, oy) = spread(GRID);
            (ox + ex, 0, oy + crate::window::grid_height(), 0)
        }
        151..=161 => {
            let (ox, ex, oy) = spread(POWER);
            (ox + ex / 2, 0, oy, 0)
        }
        _ => return None,
    })
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
struct Stored {
    accent: String,
    macros: bool,
    notice_closed: String,
}
impl Default for Stored {
    fn default() -> Self {
        Stored {
            accent: ACCENTS[0].into(),
            macros: false,
            notice_closed: String::new(),
        }
    }
}
thread_local! {
    static STORED: RefCell<Stored> = RefCell::default();
    static PAGE: Cell<Page> = const { Cell::new(Page::None) };
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    None,
    Settings,
    Macros,
}
/// The Settings or Macros page is showing.
pub fn visible() -> bool {
    PAGE.get() != Page::None
}
pub fn notice() -> Option<&'static str> {
    STORED.with_borrow(|s| (s.notice_closed != NOTICE.0).then_some(NOTICE.1))
}
pub fn macros_page() -> bool {
    PAGE.get() == Page::Macros
}

fn dir() -> Result<PathBuf, String> {
    let root = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    Ok(PathBuf::from(root).join("Lazer"))
}
/// Writes through a temporary file so a crash never leaves half a file.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    let temp = path.with_extension("tmp");
    fs::write(&temp, bytes)
        .and_then(|_| fs::rename(&temp, path))
        .map_err(|e| {
            let _ = fs::remove_file(&temp);
            format!("Cannot write {}: {e}", path.display())
        })
}
fn apply(s: &Stored) {
    ACCENT.store(rgb(&s.accent).unwrap_or(DEFAULT_ACCENT), Ordering::Relaxed);
}
/// Loads the settings (defaults if there are none) and shows the header controls.
pub fn init(w: HWND) {
    let stored = dir()
        .ok()
        .and_then(|d| fs::read(d.join("settings.json")).ok())
        .and_then(|b| serde_json::from_slice::<Stored>(&b).ok())
        .unwrap_or_default();
    apply(&stored);
    STORED.set(stored);
    header(w);
}
fn save() -> Result<(), String> {
    let bytes = STORED
        .with_borrow(serde_json::to_vec_pretty)
        .map_err(|e| e.to_string())?;
    write(&dir()?.join("settings.json"), &bytes)
}
fn header(w: HWND) {
    let macros = STORED.with_borrow(|s| s.macros);
    unsafe {
        ShowWindow(GetDlgItem(w, GEAR), SW_SHOWNA);
        ShowWindow(
            GetDlgItem(w, MACROS_TAB),
            if macros { SW_SHOWNA } else { SW_HIDE },
        );
    }
}
/// Shows the notice's X only on the Devices page while the notice is open.
pub fn devices_shown(w: HWND, on: bool) {
    unsafe {
        ShowWindow(
            GetDlgItem(w, CLOSE_NOTICE),
            if on && notice().is_some() {
                SW_SHOWNA
            } else {
                SW_HIDE
            },
        );
        ShowWindow(GetDlgItem(w, REPORT), if on { SW_SHOWNA } else { SW_HIDE });
    }
}
fn show(w: HWND, page: Page) {
    if page != Page::None {
        // Leave whatever page was showing, then hide its controls.
        crate::power::show(w, false);
        crate::studio::switch(w, false, false, false);
    }
    PAGE.set(page);
    unsafe {
        if page != Page::None {
            for id in 1..=148 {
                if !matches!(id, 10 | 13 | 14) {
                    ShowWindow(GetDlgItem(w, id), SW_HIDE);
                }
            }
        }
        for id in 151..=161 {
            ShowWindow(
                GetDlgItem(w, id),
                if page == Page::Settings {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
        }
    }
    devices_shown(w, false);
    if page == Page::Settings {
        set(w, HEX, &STORED.with_borrow(|s| s.accent.clone()));
        sync(w);
        set(
            w,
            10,
            "Settings are saved on this PC as soon as you change them.",
        );
    } else if page == Page::Macros {
        set(
            w,
            10,
            "Macros run on this PC only. Nothing is written to the devices.",
        );
    }
    crate::redraw(w);
}
/// Leaves Settings or Macros; the caller then shows its own page.
pub fn hide(w: HWND) {
    if visible() {
        show(w, Page::None);
    }
}
fn sync(w: HWND) {
    let on = STORED.with_borrow(|s| s.macros);
    set(
        w,
        MACROS,
        if on {
            "Show Macros tab: On"
        } else {
            "Show Macros tab: Off"
        },
    );
    header(w);
}
pub fn chosen(id: i32) -> bool {
    match id {
        MACROS => STORED.with_borrow(|s| s.macros),
        MACROS_TAB => macros_page(),
        GEAR => PAGE.get() == Page::Settings,
        _ => STORED
            .with_borrow(|s| {
                ACCENTS
                    .iter()
                    .position(|a| a.eq_ignore_ascii_case(&s.accent))
            })
            .is_some_and(|i| SWATCH.start() + i as i32 == id),
    }
}
/// Handles a settings control. Returns None for ids that aren't ours.
pub fn command(w: HWND, id: i32, notify: u32) -> Option<Result<(), String>> {
    let result = match id {
        GEAR => {
            show(
                w,
                if PAGE.get() == Page::Settings {
                    Page::None
                } else {
                    Page::Settings
                },
            );
            if !visible() {
                crate::studio::command(w, 13).ok();
            }
            Ok(())
        }
        MACROS_TAB => {
            show(w, Page::Macros);
            Ok(())
        }
        CLOSE_NOTICE => {
            STORED.with_borrow_mut(|s| s.notice_closed = NOTICE.0.into());
            devices_shown(w, false);
            crate::redraw(w);
            save()
        }
        REPORT => crate::support::write(w).map(|_| ()),
        HEX if notify == EN_CHANGE => accent(w, &field(w, HEX), false),
        HEX => Ok(()),
        id if SWATCH.contains(&id) => accent(w, ACCENTS[(id - SWATCH.start()) as usize], true),
        MACROS => {
            STORED.with_borrow_mut(|s| s.macros = !s.macros);
            sync(w);
            crate::redraw(w);
            save()
        }
        EXPORT => export(w),
        IMPORT => import(w),
        UPDATES => {
            set(w, 10, crate::updater::click(w));
            Ok(())
        }
        _ => return None,
    };
    Some(result)
}
const EN_CHANGE: u32 = 0x300;
fn accent(w: HWND, text: &str, from_swatch: bool) -> Result<(), String> {
    let text = text.trim().to_uppercase();
    if rgb(&text).is_none() {
        // Wait until a full #RRGGBB is typed.
        return Ok(());
    }
    if STORED.with_borrow(|s| s.accent == text) {
        return Ok(());
    }
    STORED.with_borrow_mut(|s| s.accent = text.clone());
    STORED.with_borrow(apply);
    if from_swatch {
        set(w, HEX, &text);
    }
    crate::redraw(w);
    save()
}

/// One file with everything Lazer stores.
#[derive(Deserialize, Serialize)]
struct Backup {
    lazer_backup: u32,
    #[serde(default)]
    profiles: Option<serde_json::Value>,
    #[serde(default)]
    scenes: Option<serde_json::Value>,
    #[serde(default)]
    settings: Option<serde_json::Value>,
}
const PARTS: [&str; 3] = ["profiles.json", "scenes.json", "settings.json"];
fn gather(dir: &Path) -> Result<Backup, String> {
    let part = |name: &str| -> Result<Option<serde_json::Value>, String> {
        match fs::read(dir.join(name)) {
            Ok(b) => serde_json::from_slice(&b)
                .map(Some)
                .map_err(|e| format!("Cannot read {name}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Cannot read {name}: {e}")),
        }
    };
    Ok(Backup {
        lazer_backup: 1,
        profiles: part(PARTS[0])?,
        scenes: part(PARTS[1])?,
        settings: part(PARTS[2])?,
    })
}
/// Checks every part with the same loaders the app uses, then writes them.
/// What was there before is kept in `before-import.json`.
fn restore(dir: &Path, bytes: &[u8]) -> Result<(), String> {
    let backup: Backup =
        serde_json::from_slice(bytes).map_err(|_| "That file is not a Lazer backup.")?;
    if backup.lazer_backup != 1 {
        return Err("That backup is from a newer Lazer.".into());
    }
    let parts = [backup.profiles, backup.scenes, backup.settings];
    let check = dir.join("import-check");
    fs::create_dir_all(&check).map_err(|e| e.to_string())?;
    let checked = (|| {
        for (name, value) in PARTS.iter().zip(&parts) {
            let Some(value) = value else { continue };
            let path = check.join(name);
            write(
                &path,
                &serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
            )?;
            match *name {
                "profiles.json" => crate::profiles::Profiles::load_from(path).map(drop),
                "scenes.json" => crate::scenes::read(&path).map(drop),
                _ => serde_json::from_value::<Stored>(value.clone())
                    .map(drop)
                    .map_err(|e| format!("Settings in the backup are invalid: {e}")),
            }?;
        }
        Ok::<_, String>(())
    })();
    let _ = fs::remove_dir_all(&check);
    checked?;
    let before = serde_json::to_vec_pretty(&gather(dir)?).map_err(|e| e.to_string())?;
    write(&dir.join("before-import.json"), &before)?;
    for (name, value) in PARTS.iter().zip(&parts) {
        if let Some(value) = value {
            write(
                &dir.join(name),
                &serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
            )?;
        }
    }
    Ok(())
}
fn export(w: HWND) -> Result<(), String> {
    let Some(path) = dialog(w, true) else {
        return Ok(());
    };
    let bytes = serde_json::to_vec_pretty(&gather(&dir()?)?).map_err(|e| e.to_string())?;
    write(&path, &bytes)?;
    set(w, 10, &format!("Exported to {}.", path.display()));
    Ok(())
}
fn import(w: HWND) -> Result<(), String> {
    let Some(path) = dialog(w, false) else {
        return Ok(());
    };
    let bytes = fs::read(&path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    restore(&dir()?, &bytes)?;
    init(w);
    sync(w);
    set(w, HEX, &STORED.with_borrow(|s| s.accent.clone()));
    crate::reload(w).ok();
    crate::redraw(w);
    set(
        w,
        10,
        "Imported. The previous data is kept in before-import.json in the Lazer folder.",
    );
    Ok(())
}
fn dialog(w: HWND, save: bool) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut file = [0u16; 520];
    if save {
        let name = wide("lazer-backup.json");
        file[..name.len()].copy_from_slice(&name);
    }
    let filter: Vec<u16> = "Lazer backup (*.json)\0*.json\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let ext = wide("json");
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = w;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file.as_mut_ptr();
    ofn.nMaxFile = file.len() as u32;
    ofn.lpstrDefExt = ext.as_ptr();
    ofn.Flags = OFN_NOCHANGEDIR
        | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST
        };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    if ok == 0 {
        return None;
    }
    let n = file.iter().position(|&c| c == 0).unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..n])))
}

/// Draws the gear, the notice's X and the Macros tab; the rest are ordinary buttons.
pub fn draw(dc: HDC, id: i32, r: RECT, pressed: bool) -> bool {
    match id {
        GEAR => {
            let on = PAGE.get() == Page::Settings || pressed;
            if on {
                rounded(dc, 0, 0, r.right, r.bottom, 9, tint());
            }
            icon(dc, 8, 8, 18, if on { green() } else { MUTED }, "\u{e713}");
            true
        }
        CLOSE_NOTICE => {
            rounded(
                dc,
                0,
                0,
                r.right,
                r.bottom,
                8,
                if pressed { shade(0.3) } else { tint() },
            );
            icon(dc, 8, 8, 12, WHITE, "\u{e711}");
            true
        }
        _ => false,
    }
}
/// The notice banner along the Devices header (drawn under the page's offset).
pub fn paint_notice(dc: HDC, ex: i32) {
    if let Some(text) = notice() {
        rounded(dc, 300, 72, 666 + ex, 38, 10, tint());
        icon(dc, 314, 83, 15, green(), "\u{e789}");
        label(dc, 340, 80, 14, WHITE, text);
    }
}
pub fn paint(dc: HDC) {
    let (ox, ex, oy) = crate::window::spread(crate::window::POWER);
    crate::window::offset(dc, ox + ex / 2, oy);
    if macros_page() {
        label(dc, 36, 82, 24, WHITE, "Macros");
        card(dc, 36, 150, 928, 220);
        label(dc, 60, 169, 19, green(), "Coming soon");
        for (i, line) in [
            "Record key and mouse sequences and play them back with a key.",
            "Macros run in Lazer on this PC; nothing is stored on the devices.",
            "Turn this tab off again in Settings.",
        ]
        .into_iter()
        .enumerate()
        {
            label(
                dc,
                60,
                214 + 34 * i as i32,
                15,
                if i == 0 { WHITE } else { MUTED },
                line,
            );
        }
        return;
    }
    label(dc, 36, 82, 24, WHITE, "Settings");
    for (x, y, title, lines) in [
        (
            36,
            150,
            "Appearance",
            [
                "Accent colour for buttons, highlights",
                "and selections. Type #RRGGBB or pick one.",
            ],
        ),
        (
            512,
            150,
            "Features",
            [
                "Macros run on this PC only; nothing is",
                "written to the devices. Off by default.",
            ],
        ),
        (
            36,
            370,
            "Backup",
            [
                "Profiles, lighting scenes and settings,",
                "all in one file.",
            ],
        ),
        (
            512,
            370,
            "Updates",
            [
                "Checks GitHub and installs only on click.",
                "Lazer never goes online by itself.",
            ],
        ),
    ] {
        card(dc, x, y, 452, 205);
        label(dc, x + 24, y + 19, 19, green(), title);
        for (i, line) in lines.into_iter().enumerate() {
            label(dc, x + 24, y + 56 + 24 * i as i32, 14, MUTED, line);
        }
    }
    label(
        dc,
        536,
        426,
        14,
        WHITE,
        concat!("Lazer ", env!("CARGO_PKG_VERSION")),
    );
    // Field behind the accent edit, with a chip of the current accent.
    rounded(dc, 60, 262, 180, 36, 9, INPUT);
    rounded(dc, 200, 270, 30, 20, 5, green());
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("lazer-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn shades_follow_the_accent() {
        assert_eq!(rgb(ACCENTS[0]), Some(DEFAULT_ACCENT));
        assert_eq!(shade(1.), DEFAULT_ACCENT);
        assert_eq!(shade(0.), BG);
        // The tint the app used before accents were configurable.
        let [r, g, b, _] = tint().to_le_bytes();
        assert!(r.abs_diff(0x21) <= 3 && g.abs_diff(0x39) <= 3 && b.abs_diff(0x2c) <= 3);
    }
    #[test]
    fn backup_round_trip_and_bad_import() {
        let d = temp();
        fs::write(
            d.join("settings.json"),
            r##"{"accent":"#00E5FF","macros":true}"##,
        )
        .unwrap();
        fs::write(
            d.join("profiles.json"),
            r##"{"items":[{"name":"Work","dpi":800,"brightness":50,"color":"#FF0000"}]}"##,
        )
        .unwrap();
        let bytes = serde_json::to_vec(&gather(&d).unwrap()).unwrap();
        fs::write(d.join("settings.json"), "{}").unwrap();
        restore(&d, &bytes).unwrap();
        let s: Stored =
            serde_json::from_slice(&fs::read(d.join("settings.json")).unwrap()).unwrap();
        assert_eq!((s.accent.as_str(), s.macros), ("#00E5FF", true));
        assert!(d.join("before-import.json").exists());
        // An invalid profile is refused and nothing changes.
        let before = fs::read(d.join("profiles.json")).unwrap();
        let bad = r##"{"lazer_backup":1,"profiles":{"items":[{"name":"","dpi":5,"brightness":50,"color":"x"}]}}"##;
        assert!(restore(&d, bad.as_bytes()).is_err());
        assert!(restore(&d, b"{\"hello\":1}").is_err());
        assert_eq!(fs::read(d.join("profiles.json")).unwrap(), before);
        let _ = fs::remove_dir_all(&d);
    }
}
