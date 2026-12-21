//! Changes only the active, unmirrored internal panel. No registry writes.
use crate::{INPUT, MUTED, WHITE, block, card, green, label, set};
use std::{
    cell::RefCell,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Devices::Display::*,
    Foundation::HWND,
    Graphics::Gdi::*,
    System::Power::*,
    UI::{Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*},
};

pub const TIMER: usize = 8;
pub const CONTROLS: &[(i32, i32, i32, i32, i32, &str)] = &[
    (70, 68, 321, 104, 39, "60 Hz"),
    (71, 180, 321, 104, 39, "120 Hz"),
    (72, 292, 321, 104, 39, "144 Hz"),
    (73, 404, 321, 104, 39, "240 Hz"),
    (74, 661, 321, 130, 39, "Keep"),
    (75, 801, 321, 130, 39, "Revert"),
    (76, 875, 467, 55, 30, "Automatic refresh rate"),
];
const RATES: [u32; 4] = [60, 120, 144, 240];
type Result<T> = std::result::Result<T, String>;
type Name = [u16; 32];
#[derive(Clone, Copy, PartialEq, Eq)]
struct Panel {
    name: Name,
    target: (i32, u32, u32),
    width: u32,
    height: u32,
    bits: u32,
}
#[derive(Clone, Copy)]
struct Reading {
    panel: Panel,
    hz: u32,
    rates: [bool; 4],
    /// Highest progressive rate Windows lists for the current resolution.
    max: u32,
}
fn source(paths: &[DISPLAYCONFIG_PATH_INFO]) -> Result<DISPLAYCONFIG_PATH_INFO> {
    let mut internal = paths.iter().filter(|p| {
        matches!(
            p.targetInfo.outputTechnology,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
                | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
        )
    });
    let p = internal.next().ok_or(NO_PANEL)?;
    let a = p.sourceInfo;
    if internal.next().is_some()
        || paths
            .iter()
            .filter(|path| {
                let b = path.sourceInfo;
                a.id == b.id
                    && a.adapterId.HighPart == b.adapterId.HighPart
                    && a.adapterId.LowPart == b.adapterId.LowPart
            })
            .count()
            != 1
    {
        return Err("Mirrored or ambiguous panel. Use Windows display settings.".into());
    }
    Ok(*p)
}
fn mode(name: &Name, index: u32) -> Option<DEVMODEW> {
    let mut m = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    (unsafe { EnumDisplaySettingsW(name.as_ptr(), index, &mut m) } != 0).then_some(m)
}
fn read() -> Result<Reading> {
    let err = "Display configuration unavailable. Refresh to retry.";
    let (mut n, mut m) = (0, 0);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) != 0 {
            return Err(err.into());
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut n,
            paths.as_mut_ptr(),
            &mut m,
            modes.as_mut_ptr(),
            null_mut(),
        ) != 0
        {
            return Err(err.into());
        }
        let path = source(&paths[..n as usize])?;
        let mut info = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        if DisplayConfigGetDeviceInfo(&mut info.header) != 0 {
            return Err(err.into());
        }
        let name = info.viewGdiDeviceName;
        if name[0] == 0 || !name.contains(&0) {
            return Err(err.into());
        }
        let cur = mode(&name, ENUM_CURRENT_SETTINGS).ok_or(err)?;
        let target = path.targetInfo;
        let panel = Panel {
            name,
            target: (
                target.adapterId.HighPart,
                target.adapterId.LowPart,
                target.id,
            ),
            width: cur.dmPelsWidth,
            height: cur.dmPelsHeight,
            bits: cur.dmBitsPerPel,
        };
        let mut rates = [false; 4];
        let mut max = 0;
        for i in 0..4096 {
            let Some(candidate) = mode(&name, i) else {
                break;
            };
            let same = candidate.dmPelsWidth == panel.width
                && candidate.dmPelsHeight == panel.height
                && candidate.dmBitsPerPel == panel.bits
                && candidate.Anonymous2.dmDisplayFlags & DM_INTERLACED == 0;
            if same {
                max = max.max(candidate.dmDisplayFrequency);
            }
            if same
                && let Some(index) = RATES
                    .iter()
                    .position(|&r| r == candidate.dmDisplayFrequency)
            {
                rates[index] = true;
            }
        }
        if cur.dmDisplayFrequency < 2 {
            return Err(err.into());
        }
        Ok(Reading {
            panel,
            hz: cur.dmDisplayFrequency,
            rates,
            max: max.max(cur.dmDisplayFrequency),
        })
    }
}
fn change(old: Reading, hz: u32) -> Result<()> {
    let mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        dmFields: DM_DISPLAYFREQUENCY | DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL,
        dmPelsWidth: old.panel.width,
        dmPelsHeight: old.panel.height,
        dmBitsPerPel: old.panel.bits,
        dmDisplayFrequency: hz,
        ..Default::default()
    };
    for flags in [CDS_TEST, 0] {
        if unsafe {
            ChangeDisplaySettingsExW(
                old.panel.name.as_ptr(),
                &mode,
                null_mut(),
                flags,
                std::ptr::null(),
            )
        } != DISP_CHANGE_SUCCESSFUL
        {
            return Err("Windows declined this display mode.".into());
        }
    }
    Ok(())
}
struct State {
    reading: Option<Reading>,
    trial: Option<(Reading, u32, Instant)>,
    /// Automatic rate: 60 Hz on battery, the panel's maximum on AC.
    battery: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            reading: None,
            trial: None,
            battery: std::env::var_os("LAZER_NO_DISPLAY_AUTO").is_none(),
        }
    }
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
fn on_battery() -> bool {
    let mut power = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut power) != 0 && power.ACLineStatus == 0 }
}
fn render(w: HWND) {
    let (r, trial, battery) = STATE.with_borrow(|s| (s.reading, s.trial.is_some(), s.battery));
    let locked = battery && on_battery();
    for &(id, _, _, _, _, caption) in CONTROLS {
        let enabled = match id {
            70..=73 => !trial && !locked && r.is_some_and(|v| v.rates[(id - 70) as usize]),
            74 | 75 => trial,
            _ => !trial && (battery || r.is_some_and(|v| v.rates[0])),
        };
        let text = if id == 76 && battery {
            "On"
        } else if id <= 73 && !r.is_some_and(|v| v.rates[(id - 70) as usize]) {
            "--"
        } else {
            caption
        };
        set(w, id, text);
        unsafe {
            EnableWindow(GetDlgItem(w, id), enabled as i32);
        }
    }
    unsafe {
        RedrawWindow(
            w,
            std::ptr::null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN,
        );
    }
}
fn refresh() -> Result<Reading> {
    let value = read();
    STATE.with_borrow_mut(|s| s.reading = value.as_ref().ok().copied());
    value
}
fn revert(w: HWND) -> Result<()> {
    let Some((old, hz, _)) = STATE.with_borrow(|s| s.trial) else {
        return Ok(());
    };
    let now = refresh()?;
    if now.panel != old.panel {
        return Err("Panel changed. Check Windows display settings.".into());
    }
    if now.hz == hz {
        change(now, old.hz)?;
    }
    STATE.with_borrow_mut(|s| s.trial = None);
    unsafe {
        KillTimer(w, TIMER);
    }
    refresh()?;
    Ok(())
}
/// Applies the automatic rate for the current power source: 60 Hz on
/// battery, the panel's highest listed rate on AC. Unknown power states and
/// rates the panel does not list are left alone.
fn battery_sync() -> Result<()> {
    if !STATE.with_borrow(|s| s.battery) {
        return Ok(());
    }
    let mut power = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut power) } == 0 || power.ACLineStatus > 1 {
        return Ok(());
    }
    let now = refresh()?;
    let want = if power.ACLineStatus == 0 {
        if !now.rates[0] {
            return Ok(());
        }
        60
    } else {
        now.max
    };
    if now.hz != want {
        change(now, want)?;
        let after = refresh()?;
        if after.hz != want {
            return Err(format!(
                "Windows reported {} Hz after requesting {want} Hz.",
                after.hz
            ));
        }
    }
    Ok(())
}
/// Called once after the window opens so the automatic rate takes effect.
/// A desktop PC has no laptop panel; automatic refresh then does nothing, quietly.
const NO_PANEL: &str = "No active internal display detected.";
pub fn start(w: HWND) {
    if let Err(e) = battery_sync()
        && e != NO_PANEL
    {
        set(w, 10, &e);
    }
}
fn action(w: HWND, id: i32) -> Result<()> {
    match id {
        69 => {
            refresh()?;
            set(w, 10, "Only supported refresh rates are available.");
        }
        74 => {
            if let Some((old, hz, _)) = STATE.with_borrow(|s| s.trial) {
                let now = refresh()?;
                if now.panel != old.panel || now.hz != hz {
                    return Err("Could not verify the preview.".into());
                }
                STATE.with_borrow_mut(|s| s.trial = None);
                unsafe {
                    KillTimer(w, TIMER);
                }
                set(w, 10, "Refresh rate kept for this Windows session.");
            }
        }
        75 => {
            revert(w)?;
            set(w, 10, "Display preview ended.");
        }
        76 if STATE.with_borrow(|s| s.trial.is_none()) => {
            STATE.with_borrow_mut(|s| s.battery = !s.battery);
            battery_sync()?;
            set(
                w,
                10,
                if STATE.with_borrow(|s| s.battery) {
                    "Automatic: 60 Hz on battery, highest rate when plugged in."
                } else {
                    "Automatic refresh rate off for this session."
                },
            );
        }
        70..=73 if STATE.with_borrow(|s| s.trial.is_none()) => {
            if STATE.with_borrow(|s| s.battery) && on_battery() {
                return Err("Turn off the 60 Hz battery option to preview another rate.".into());
            }
            let i = (id - 70) as usize;
            let previous = STATE.with_borrow(|s| s.reading);
            let old = refresh()?;
            if previous.is_none_or(|p| p.panel != old.panel) {
                return Err("Display changed. Check the new settings and try again.".into());
            }
            if !old.rates[i] {
                return Err("Refresh rate unavailable.".into());
            }
            if old.hz == RATES[i] {
                return Ok(());
            }
            if unsafe { SetTimer(w, TIMER, 1000, None) } == 0 {
                return Err("Cannot schedule a timed preview.".into());
            }
            if let Err(e) = change(old, RATES[i]) {
                unsafe {
                    KillTimer(w, TIMER);
                }
                return Err(e);
            }
            STATE.with_borrow_mut(|s| {
                s.trial = Some((old, RATES[i], Instant::now() + Duration::from_secs(15)))
            });
            refresh()?;
            set(
                w,
                10,
                "Choose Keep within 15 seconds or the previous rate will return.",
            );
        }
        _ => {}
    }
    Ok(())
}
pub fn command(w: HWND, id: i32) -> Result<()> {
    let result = action(w, id);
    render(w);
    result
}
pub fn tick(w: HWND) {
    if STATE.with_borrow(|s| s.trial.is_some_and(|(_, _, end)| Instant::now() >= end)) {
        if let Err(e) = revert(w) {
            unsafe {
                KillTimer(w, TIMER);
            }
            set(w, 10, &e);
        } else {
            set(w, 10, "Display preview ended.");
        }
    }
    render(w);
}
pub fn power_changed(w: HWND) {
    if !STATE.with_borrow(|s| s.battery) {
        return;
    }
    if let Err(e) = revert(w).and_then(|_| battery_sync())
        && e != NO_PANEL
    {
        set(w, 10, &e);
    }
    render(w);
}
pub fn close(w: HWND) {
    // Only an unconfirmed preview is undone. The automatic rate stays, so a
    // laptop on battery is not switched back to a high rate on exit.
    let _ = revert(w);
}
pub fn chosen(id: u32) -> bool {
    STATE.with_borrow(|s| match id {
        70..=73 => s.reading.is_some_and(|r| r.hz == RATES[(id - 70) as usize]),
        76 => s.battery,
        _ => false,
    })
}
pub fn paint(dc: HDC) {
    let ex = crate::window::spread(crate::window::POWER).1;
    card(dc, 36, 159, 928 + ex, 409);
    label(dc, 68, 185, 19, green(), "Laptop display");
    STATE.with_borrow(|s| {
        let current = s
            .reading
            .map_or("Internal display unavailable".into(), |r| {
                format!(
                    "{} x {}     /     {} Hz",
                    r.panel.width, r.panel.height, r.hz
                )
            });
        label(dc, 68, 219, 24, WHITE, &current);
        label(dc, 68, 285, 15, MUTED, "Refresh rate");
        let text = if let Some((_, _, end)) = s.trial {
            format!(
                "Reverting in {} seconds",
                end.saturating_duration_since(Instant::now()).as_secs() + 1
            )
        } else {
            if s.battery && on_battery() {
                "On battery Lazer keeps 60 Hz. Turn off Automatic below to choose another rate."
                    .into()
            } else {
                "Select an available rate for a 15-second preview.".into()
            }
        };
        label(dc, 68, 377, 15, MUTED, &text);
        block(dc, 68, 419, 864 + ex, 1, INPUT);
        label(dc, 68, 452, 18, WHITE, "Automatic refresh rate");
        label(
            dc,
            68,
            485,
            15,
            MUTED,
            "60 Hz on battery. The panel's highest rate when plugged in.",
        );
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires a Windows desktop with an active internal panel"]
    fn live_panel_readonly() {
        let r = read().expect("internal panel");
        eprintln!(
            "Internal panel {} x {}, {} Hz, availability {:?}, max {} Hz",
            r.panel.width, r.panel.height, r.hz, r.rates, r.max
        );
    }
    #[test]
    fn reject_external_or_cloned_panel() {
        let mut p = DISPLAYCONFIG_PATH_INFO::default();
        p.targetInfo.outputTechnology = DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI;
        assert!(source(&[p]).is_err());
        let mut internal = p;
        internal.targetInfo.outputTechnology = DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED;
        assert!(source(&[internal, p]).is_err());
        p.sourceInfo.id = 2;
        assert!(source(&[internal, p]).is_ok());
        assert!(source(&[internal, internal]).is_err());
    }
}
