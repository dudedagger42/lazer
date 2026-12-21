use crate::{
    BG, GREEN, INPUT, MUTED, WHITE, block, card, icon, label,
    peripheral::blade::{self, Controller, Snapshot},
    set,
};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub const TIMER: usize = 3;
#[derive(Default)]
struct State {
    visible: bool,
    snapshot: Option<Snapshot>,
    pending: Option<(u8, u8)>,
    selected: Option<u8>,
    fan: Option<bool>,
    expires: Option<Instant>,
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
pub fn visible() -> bool {
    STATE.with_borrow(|s| s.visible)
}
pub fn chosen(id: u32) -> bool {
    STATE.with_borrow(|s| match id {
        40 => s.visible,
        42 | 43 => s.fan == Some(id == 43),
        45..=52 => s.selected == Some(blade::CAPS[(id - 45) as usize]),
        _ => false,
    })
}
fn redraw(w: HWND) {
    if visible() {
        unsafe {
            RedrawWindow(
                w,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
        }
    }
}
pub fn show(w: HWND, on: bool) {
    if visible() == on {
        return;
    }
    STATE.with_borrow_mut(|s| {
        s.visible = on;
        s.fan = None;
        s.selected = None;
    });
    unsafe {
        for id in 1..=53 {
            if matches!(id, 10 | 13 | 14 | 39 | 40) {
                continue;
            }
            let child = GetDlgItem(w, id);
            if !child.is_null() {
                ShowWindow(child, if (id >= 41) == on { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }
    if !on {
        set(w, 10, "Ready. Changes are sent only when applied.");
    }
}
fn refresh() -> Result<(), String> {
    STATE.with_borrow_mut(|s| s.snapshot = None);
    let snapshot = Controller::connect()?.snapshot()?;
    STATE.with_borrow_mut(|s| s.snapshot = Some(snapshot));
    Ok(())
}
fn arm(w: HWND) -> Result<(), String> {
    if unsafe { SetTimer(w, TIMER, 500, None) } == 0 {
        return Err("Could not schedule verification. No change made.".into());
    }
    Ok(())
}
fn disarm_if_idle(w: HWND) {
    if STATE.with_borrow(|s| s.pending.is_none() && s.expires.is_none()) {
        unsafe {
            KillTimer(w, TIMER);
        }
    }
}
fn restore(w: HWND) -> Result<(), String> {
    Controller::connect()?.auto()?;
    STATE.with_borrow_mut(|s| {
        s.expires = None;
        s.fan = None;
    });
    disarm_if_idle(w);
    Ok(())
}
pub fn stop_boost(w: HWND) {
    if STATE.with_borrow(|s| s.expires.is_none()) {
        return;
    }
    match restore(w) {
        Ok(()) => {
            let _ = refresh();
            set(w, 10, "Cooling boost ended. Firmware Auto verified.");
        }
        Err(e) => {
            STATE.with_borrow_mut(|s| s.expires = Some(Instant::now() + Duration::from_secs(10)));
            set(
                w,
                10,
                &format!("Auto restore failed: {e}. Check cooling controls."),
            );
        }
    }
    redraw(w);
}
pub fn power_changed(w: HWND) {
    if !blade::supply().0 {
        stop_boost(w)
    }
    redraw(w);
}
pub fn tick(w: HWND) {
    if STATE.with_borrow(|s| {
        s.expires
            .is_some_and(|t| Instant::now() >= t || !blade::supply().0)
    }) {
        stop_boost(w);
    }
    let pending = STATE.with_borrow(|s| s.pending);
    if let Some((cap, left)) = pending {
        let read = Controller::connect().and_then(|ec| ec.cap());
        if read == Ok(cap) || left <= 1 {
            STATE.with_borrow_mut(|s| {
                s.pending = None;
                s.selected = None;
            });
            let _ = refresh();
            set(
                w,
                10,
                if read == Ok(cap) {
                    "Charge limit verified by the Blade."
                } else {
                    "Charge change unconfirmed. Refresh before retrying."
                },
            );
        } else {
            STATE.with_borrow_mut(|s| s.pending = Some((cap, left - 1)));
        }
    }
    disarm_if_idle(w);
    redraw(w);
}
pub fn command(w: HWND, id: i32) -> Result<(), String> {
    if id == 40 {
        show(w, true)
    }
    if !visible() {
        return Ok(());
    }
    let result = action(w, id);
    disarm_if_idle(w);
    redraw(w);
    result
}
fn action(w: HWND, id: i32) -> Result<(), String> {
    match id {
        40 | 41 => {
            refresh()?;
            set(
                w,
                10,
                "Blade 16 readings updated. Select a setting and apply to change it.",
            );
        }
        42 | 43 => {
            if id == 43 && !blade::supply().0 {
                return Err("Connect AC power for cooling boost.".into());
            }

            STATE.with_borrow_mut(|s| s.fan = Some(id == 43));
            set(w, 10, "Fan choice ready. Apply fans changes both fans.");
        }
        44 => {
            let boost = STATE
                .with_borrow(|s| s.fan)
                .ok_or("Select Auto or 5 min boost first.")?;
            if boost {
                let ec = Controller::connect()?;
                arm(w)?;
                // If a partial write and its immediate rollback both fail,
                // keep a short restore deadline instead of abandoning manual mode.
                ec.boost(|| {
                    STATE.with_borrow_mut(|s| {
                        s.expires = Some(Instant::now() + Duration::from_secs(3));
                    })
                })?;
                STATE.with_borrow_mut(|s| {
                    s.fan = None;
                    s.expires = Some(Instant::now() + Duration::from_secs(300));
                });
            } else {
                restore(w)?;
            }
            if refresh().is_err() {
                return Err("Mode changed, but readings unavailable. Refresh to retry.".into());
            }
            set(
                w,
                10,
                if boost {
                    "Both targets verified at 5000 RPM. Firmware Auto returns in five minutes."
                } else {
                    "Automatic fan control verified."
                },
            );
        }
        45..=52 => {
            if STATE.with_borrow(|s| s.pending.is_some()) {
                return Err("Checking the last charge limit change.".into());
            }
            STATE.with_borrow_mut(|s| s.selected = Some(blade::CAPS[(id - 45) as usize]));
            set(
                w,
                10,
                "Apply limit changes the charge ceiling stored on the laptop.",
            );
        }
        53 => {
            let cap = STATE
                .with_borrow(|s| s.selected)
                .ok_or("Select a charge limit or Off first.")?;
            if STATE.with_borrow(|s| s.pending.is_some()) {
                return Err("Already checking the charge limit.".into());
            }
            let ec = Controller::connect()?;
            arm(w)?;
            if ec.set_cap(cap)? {
                STATE.with_borrow_mut(|s| s.pending = Some((cap, 6)));
                set(w, 10, "Charge request sent. Checking the new limit...");
            } else {
                refresh()?;
                set(w, 10, "That limit is already active. No change sent.");
            }
        }
        _ => {}
    }
    Ok(())
}
pub fn paint(dc: HDC) {
    block(dc, 0, 55, 1000, 593, BG);
    label(dc, 38, 79, 26, WHITE, "Blade 16");
    label(
        dc,
        39,
        117,
        14,
        MUTED,
        "2023   ·   RZ09-0483   ·   Experimental controls",
    );
    label(dc, 596, 94, 16, WHITE, &blade::supply().1);
    for x in [36, 510] {
        card(dc, x, 159, 454, 409);
    }
    STATE.with_borrow(|s| {
        icon(dc, 60, 186, 19, GREEN, "\u{e9d9}");
        icon(dc, 534, 186, 19, GREEN, "\u{e83f}");
        let snap = s.snapshot.as_ref();
        label(dc, 90, 181, 19, WHITE, "Cooling");
        for i in 0..2 {
            let x = 60 + i as i32 * 208;
            label(
                dc,
                x,
                230,
                13,
                MUTED,
                if i == 0 {
                    "FAN 1   /   RPM"
                } else {
                    "FAN 2   /   RPM"
                },
            );
            let speed = snap.map_or("--".into(), |r| r.rpm[i].to_string());
            label(dc, x, 251, 34, WHITE, &speed);
            block(dc, x, 302, 184, 4, INPUT);
            if let Some(r) = snap {
                block(
                    dc,
                    x,
                    302,
                    (r.rpm[i] as i32 * 184 / 6000).min(184),
                    4,
                    GREEN,
                );
                label(
                    dc,
                    x,
                    316,
                    15,
                    MUTED,
                    if r.manual[i] {
                        "Manual"
                    } else {
                        "Firmware Auto"
                    },
                );
            }
        }
        label(
            dc,
            60,
            368,
            14,
            WHITE,
            "Boost requests 5,000 RPM for both fans on AC power.",
        );
        let info = if let Some(end) = s.expires {
            let n = end.saturating_duration_since(Instant::now()).as_secs();
            format!("Auto in {}:{:02}", n / 60, n % 60)
        } else {
            "Auto restores firmware control.".into()
        };
        label(dc, 60, 499, 14, MUTED, &info);
        label(dc, 564, 181, 19, WHITE, "Battery");
        label(dc, 534, 230, 13, MUTED, "ACTIVE CHARGE LIMIT");
        let limit = snap.map_or("--".into(), |r| {
            if r.cap == 100 {
                "Off".into()
            } else {
                format!("{}%", r.cap)
            }
        });
        label(dc, 534, 251, 34, WHITE, &limit);
        label(
            dc,
            534,
            311,
            14,
            MUTED,
            "Off removes the charge cap. This setting persists.",
        );
        label(
            dc,
            534,
            499,
            14,
            MUTED,
            if s.pending.is_some() {
                "Checking controller..."
            } else {
                "Select a limit, then apply."
            },
        );
    });
    block(dc, 0, 598, 1000, 1, INPUT);
    icon(dc, 18, 617, 16, MUTED, "\u{e946}");
}
