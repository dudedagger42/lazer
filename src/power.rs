use crate::{
    GREEN, INPUT, MUTED, WHITE, card, cpu, display, label,
    peripheral::blade::{self, Controller, Snapshot},
    rounded, set, wide,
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
    page: u32,
    ac: bool,
    current: Option<cpu::Policy>,
    prior: [Option<cpu::Policy>; 2],
    mode: Option<u32>,
    level: Option<u32>,
    last_limit: Option<u8>,
    snapshot: Option<Snapshot>,
    cap: Option<u8>,
    pending: Option<(u8, u8)>,
    selected: Option<u8>,
    fan: Option<u32>,
    owns_max: bool,
    expires: Option<Instant>,
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
pub fn visible() -> bool {
    STATE.with_borrow(|s| s.visible)
}
pub fn chosen(id: u32) -> bool {
    STATE.with_borrow(|s| match id {
        40 => s.visible,
        42 | 43 | 77 => s.fan.map_or_else(
            || match id {
                77 => s.snapshot.as_ref().is_some_and(|v| v.max_fan == Some(true)),
                43 => s.expires.is_some() && !s.owns_max,
                _ => s
                    .snapshot
                    .as_ref()
                    .is_some_and(|v| v.manual == [false; 2] && v.max_fan == Some(false)),
            },
            |choice| choice == id,
        ),
        54..=56 => s.page == id,
        57 | 58 => s.ac == (id == 57),
        59..=61 => s.mode == Some(id),
        62..=65 => s.mode == Some(61) && s.level == Some(id),
        68 => limit(s) < 100,
        70..=76 => display::chosen(id),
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
        s.page = 54;
        s.ac = blade::supply().0;
        s.mode = None;
        s.level = None;
        s.fan = None;
        s.selected = None;
    });
    unsafe {
        for id in 1..=89 {
            if matches!(id, 10 | 13 | 14 | 39 | 40) {
                continue;
            }
            let child = GetDlgItem(w, id);
            if !child.is_null() {
                ShowWindow(
                    child,
                    if (id >= 41) == on && (!on || belongs(id, 54)) {
                        SW_SHOWNA
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
    }
    if on {
        // The Blade page's Power button sits where the Display tab is.
        unsafe {
            ShowWindow(GetDlgItem(w, 40), SW_HIDE);
        }
    } else {
        set(w, 10, "Ready. Changes are sent only when applied.");
    }
}
fn refresh() -> Result<(), String> {
    if STATE.with_borrow(|s| s.page == 55) {
        STATE.with_borrow_mut(|s| s.cap = None);
        let cap = Controller::connect()?.cap()?;
        STATE.with_borrow_mut(|s| s.cap = Some(cap));
        return Ok(());
    }
    STATE.with_borrow_mut(|s| {
        s.snapshot = None;
        s.cap = None;
    });
    let read = || Controller::connect()?.snapshot();
    let snapshot = read().or_else(|e| {
        if e == "Firmware check failed" || e.starts_with("Controller response unconfirmed") {
            std::thread::sleep(Duration::from_millis(37));
            read()
        } else {
            Err(e)
        }
    })?;
    STATE.with_borrow_mut(|s| {
        s.cap = Some(snapshot.cap);
        s.snapshot = Some(snapshot);
    });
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
fn restore(w: HWND, explicit: bool) -> Result<(), String> {
    let ec = Controller::connect()?;
    let owns_max = STATE.with_borrow(|s| s.owns_max);
    if owns_max || explicit {
        ec.set_max(false, || {})?;
    }
    if !owns_max || explicit {
        ec.auto()?;
    }
    STATE.with_borrow_mut(|s| s.owns_max = false);
    STATE.with_borrow_mut(|s| {
        s.expires = None;
        s.fan = None;
    });
    disarm_if_idle(w);
    Ok(())
}
pub fn stop_boost(w: HWND) {
    if STATE.with_borrow(|s| s.expires.is_none() && !s.owns_max) {
        return;
    }
    match restore(w, false) {
        Ok(()) => {
            let _ = refresh();
            set(w, 10, "Cooling override released.");
        }
        Err(e) => {
            let _ = arm(w);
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
pub fn needs_controller() -> bool {
    STATE.with_borrow(|s| s.owns_max || s.expires.is_some())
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
    sync_controls(w);
    redraw(w);
}
pub fn command(w: HWND, id: i32) -> Result<(), String> {
    if id == 40 {
        show(w, true)
    }
    if !visible() {
        return Ok(());
    }
    let page = STATE.with_borrow(|s| s.page);
    if id > 41 && !belongs(id, page) {
        return Ok(());
    }
    let result = action(w, id).map_err(|e| {
        if e == "Firmware check failed" || e.starts_with("Controller response unconfirmed") {
            "Blade did not confirm. Close other hardware controllers and refresh before retrying."
                .to_string()
        } else {
            e
        }
    });
    sync_controls(w);
    disarm_if_idle(w);
    redraw(w);
    result
}
fn action(w: HWND, id: i32) -> Result<(), String> {
    match id {
        54..=56 => {
            STATE.with_borrow_mut(|s| s.page = id as u32);
            if id == 56 {
                return display::command(w, 69);
            }
            if id == 54 {
                read_policy();
            }
            if id == 54 || STATE.with_borrow(|s| s.cap.is_none()) {
                refresh()?;
            }
            set(
                w,
                10,
                "Select a setting and apply to change it. Refresh updates the readings.",
            );
        }
        57 | 58 => {
            STATE.with_borrow_mut(|s| s.ac = id == 57);
            read_policy();
            set(
                w,
                10,
                "Changes apply to the selected power source in your current Windows power plan.",
            );
        }
        59..=65 => {
            STATE.with_borrow_mut(|s| {
                if id >= 62 {
                    s.mode = Some(61);
                    s.level = Some(id as u32);
                } else {
                    s.mode = Some(id as u32);
                }
            });
            set(
                w,
                10,
                "Review the CPU settings below. Apply mode updates your Windows power plan.",
            );
        }
        66 | 67 => apply_policy(w, id == 67)?,
        70..=76 => return display::command(w, id),
        40 | 41 => {
            if STATE.with_borrow(|s| s.page == 56) {
                return display::command(w, 69);
            }
            read_policy();
            STATE.with_borrow_mut(|s| {
                s.selected = None;
                s.fan = None;
            });

            refresh()?;
            set(
                w,
                10,
                "Blade 16 readings updated. Select a setting and apply to change it.",
            );
        }
        42 | 43 | 77 => {
            if id != 42 && !blade::supply().0 {
                return Err("Connect AC power for cooling boost.".into());
            }

            STATE.with_borrow_mut(|s| s.fan = Some(id as u32));
            set(w, 10, "Fan choice ready. Apply fans changes both fans.");
        }
        44 => {
            let choice = STATE
                .with_borrow(|s| s.fan)
                .ok_or("Select Auto, timed boost or Max fan first.")?;
            if choice == 77 {
                if STATE.with_borrow(|s| s.expires.is_some()) {
                    return Err("Choose Auto before Max fan.".into());
                }
                let ec = Controller::connect()?;
                arm(w)?;
                ec.set_max(true, || {
                    STATE.with_borrow_mut(|s| {
                        s.owns_max = true;
                        s.expires = Some(Instant::now() + Duration::from_secs(3));
                    })
                })?;
                STATE.with_borrow_mut(|s| {
                    s.fan = None;
                    s.expires = None;
                });
            } else if choice == 43 {
                if STATE.with_borrow(|s| s.owns_max) {
                    return Err("Choose Auto before timed boost.".into());
                }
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
                restore(w, true)?;
            }
            if refresh().is_err() {
                return Err("Mode changed, but readings unavailable. Refresh to retry.".into());
            }
            set(
                w,
                10,
                if choice == 77 {
                    "Max fan verified. Auto returns on unplug, suspend or normal exit."
                } else if choice == 43 {
                    "Both targets verified at 5000 RPM. Firmware Auto returns in five minutes."
                } else {
                    "Automatic fan control verified."
                },
            );
        }
        68 => {
            let next = STATE.with_borrow(|s| {
                if limit(s) < 100 {
                    100
                } else {
                    s.last_limit.unwrap_or(60)
                }
            });
            choose_limit(w, next)?;
        }
        45 => {
            let pick = unsafe {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return Err("Could not open limit menu.".into());
                }
                for cap in &blade::CAPS[..7] {
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        *cap as usize,
                        wide(&format!("{cap}%")).as_ptr(),
                    );
                }
                let mut pos = Default::default();
                GetWindowRect(GetDlgItem(w, 45), &mut pos);
                let picked = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY,
                    pos.left,
                    pos.bottom,
                    0,
                    w,
                    std::ptr::null(),
                );
                DestroyMenu(menu);
                picked
            };
            if pick > 0 {
                choose_limit(w, pick as u8)?;
            }
        }
        53 => {
            if STATE.with_borrow(|s| s.cap.is_none()) {
                return Err("Refresh the charge reading first.".into());
            }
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

fn belongs(id: i32, page: u32) -> bool {
    match id {
        41 | 54..=56 => true,
        42..=44 | 77 | 57..=67 => page == 54,
        45 | 53 | 68 => page == 55,
        70..=76 => page == 56,
        _ => false,
    }
}
fn sync_controls(w: HWND) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    if !visible() {
        return;
    }
    let (page, cap, ready, restore) = STATE.with_borrow(|s| {
        (
            s.page,
            limit(s),
            s.pending.is_none() && s.cap.is_some(),
            s.prior[s.ac as usize].is_some(),
        )
    });
    unsafe {
        for id in 41..=89 {
            let child = GetDlgItem(w, id);
            if child.is_null() {
                continue;
            }
            ShowWindow(
                child,
                if belongs(id, page) {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
        }
        EnableWindow(GetDlgItem(w, 67), restore as i32);
        let (cpu, fan) =
            STATE.with_borrow(|s| (s.current.is_some() && desired(s).is_some(), s.fan.is_some()));
        EnableWindow(GetDlgItem(w, 66), cpu as i32);
        EnableWindow(GetDlgItem(w, 44), fan as i32);
        let changed = STATE.with_borrow(|s| s.selected.is_some() && s.selected != s.cap);
        EnableWindow(GetDlgItem(w, 53), (ready && changed) as i32);
        for id in [45, 68] {
            EnableWindow(GetDlgItem(w, id), (ready && (id != 45 || cap < 100)) as i32);
        }
    }
    let caption = if STATE.with_borrow(|s| s.cap.is_none()) {
        "--".into()
    } else if cap == 100 {
        "Off".into()
    } else {
        format!("{cap}%    \u{25be}")
    };
    set(w, 45, &caption);
}
fn read_policy() {
    let ac = STATE.with_borrow(|s| s.ac);
    let policy = cpu::read(ac).ok();
    STATE.with_borrow_mut(|s| {
        s.current = policy;
        s.mode = None;
        s.level = None;
        if let Some(p) = policy {
            match (p.max, p.boost) {
                (100, 0) => s.mode = Some(59),
                (60, 0) => s.mode = Some(60),
                values => {
                    s.level = (62..=65).find(|i| level(*i) == values);
                    s.mode = Some(61);
                }
            }
        }
    });
}
fn level(id: u32) -> (u32, u32) {
    match id {
        62 => (50, 0),
        63 => (75, 0),
        64 => (100, 0),
        _ => (100, 1),
    }
}
fn desired(s: &State) -> Option<(u32, u32)> {
    match s.mode {
        Some(59) => Some((100, 0)),
        Some(60) => Some((60, 0)),
        Some(61) => s.level.map(level),
        _ => None,
    }
}
fn apply_policy(w: HWND, restore: bool) -> Result<(), String> {
    let (ac, before, prior, target) =
        STATE.with_borrow(|s| (s.ac, s.current, s.prior[s.ac as usize], desired(s)));
    let before = before.ok_or("Windows CPU settings unavailable. Refresh to retry.")?;
    let (max, boost) = if restore {
        let p = prior.ok_or("No prior mode in this session.")?;
        if !before.same_plan(p) {
            return Err("Switch back to the original Windows power plan first.".into());
        }
        (p.max, p.boost)
    } else {
        target.ok_or("Choose a CPU level first.")?
    };
    if (max, boost) == (before.max, before.boost) {
        return Err("Already active. No change sent.".into());
    }
    let now = cpu::apply(ac, before, max, boost)?;
    STATE.with_borrow_mut(|s| {
        s.prior[ac as usize] = if restore { None } else { Some(before) };
        s.current = Some(now);
    });
    if restore {
        read_policy();
    }
    set(
        w,
        10,
        "Windows CPU settings verified. This change persists in the active power plan.",
    );
    Ok(())
}
fn limit(s: &State) -> u8 {
    s.selected.or(s.cap).unwrap_or(100)
}
fn choose_limit(w: HWND, next: u8) -> Result<(), String> {
    STATE.with_borrow_mut(|s| {
        if s.cap.is_none() || s.pending.is_some() {
            return Err("Refresh the charge reading first.".to_string());
        }
        let old = limit(s);
        if old < 100 && blade::CAPS.contains(&old) {
            s.last_limit = Some(old);
        }
        s.selected = Some(next);
        Ok(())
    })?;
    set(
        w,
        10,
        "Preview only. Apply limit saves this setting to your Blade.",
    );
    Ok(())
}
fn slider_value(x: i32) -> u8 {
    (((x.clamp(500, 746) - 500 + 20) / 41) * 5 + 50) as u8
}
pub fn slider(w: HWND, msg: u32, b: isize) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let x = b as i16 as i32 - crate::window::spread(crate::window::POWER).1 / 2;
    let y = (b >> 16) as i16 as i32;
    unsafe {
        if msg == WM_LBUTTONDOWN {
            if !(90..=910).contains(&x)
                || !(366..=404).contains(&y)
                || !STATE.with_borrow(|s| {
                    s.visible && s.page == 55 && s.pending.is_none() && limit(s) < 100
                })
            {
                return false;
            }
            SetCapture(w);
        } else if GetCapture() != w {
            return false;
        }
        if msg == WM_LBUTTONUP {
            ReleaseCapture();
        }
    }
    if STATE.with_borrow(|s| s.visible && s.page == 55 && limit(s) != slider_value(x))
        && choose_limit(w, slider_value(x)).is_ok()
    {
        sync_controls(w);
        redraw(w);
    }
    true
}
pub fn paint(dc: HDC) {
    let (ox, _, oy) = crate::window::spread(crate::window::POWER);
    crate::window::offset(dc, ox, oy);
    label(dc, 36, 82, 24, WHITE, "Blade 16");
    label(dc, 623, 92, 14, MUTED, &blade::supply().1);
    STATE.with_borrow(|s| match s.page {
        55 => battery(dc, s),
        56 => display::paint(dc),
        _ => performance(dc, s),
    });
}
fn performance(dc: HDC, s: &State) {
    // Each card takes half the extra width.
    let ex = crate::window::spread(crate::window::POWER).1;
    card(dc, 36, 150, 536 + ex / 2, 425);
    card(dc, 596 + ex / 2, 150, 368 + ex - ex / 2, 425);
    label(dc, 60, 169, 19, GREEN, "Performance modes");
    label(dc, 60, 368, 15, WHITE, "CPU");
    let actual = s
        .current
        .map_or("Windows settings unavailable".into(), |p| {
            format!(
                "Current   {}% max   /   Boost {}",
                p.max,
                if p.boost == 0 { "off" } else { "on" }
            )
        });
    label(dc, 228, 370, 14, MUTED, &actual);
    let preview = desired(s).map_or("Select a CPU level".into(), |(max, boost)| {
        format!(
            "{}% maximum   /   Boost {}",
            max,
            if boost == 0 { "off" } else { "on" }
        )
    });
    label(dc, 60, 451, 15, WHITE, &preview);
    label(
        dc,
        60,
        475,
        14,
        MUTED,
        "Updates the Windows power plan for the selected power source.",
    );
    crate::window::offset(dc, ex / 2, 0);
    let bar = 144 + ex / 4;
    label(dc, 620, 169, 19, GREEN, "Cooling");
    for i in 0..2 {
        let x = 620 + i as i32 * (160 + ex / 4);
        label(
            dc,
            x,
            219,
            14,
            MUTED,
            if i == 0 {
                "Fan 1   /   RPM"
            } else {
                "Fan 2   /   RPM"
            },
        );
        let rpm = s
            .snapshot
            .as_ref()
            .map_or("--".into(), |v| v.rpm[i].to_string());
        label(dc, x, 241, 32, WHITE, &rpm);
        rounded(dc, x, 291, bar, 5, 2, INPUT);
        if let Some(v) = &s.snapshot {
            let n = (v.rpm[i] as i32 * bar / 6000).min(bar);
            if n > 0 {
                rounded(dc, x, 291, n, 5, 2, GREEN);
            }
            label(
                dc,
                x,
                305,
                14,
                MUTED,
                if v.max_fan == Some(true) {
                    "Max fan"
                } else if v.manual[i] {
                    "Manual"
                } else {
                    "Firmware auto"
                },
            );
        }
    }
    label(
        dc,
        620,
        417,
        15,
        WHITE,
        if s.fan.map_or_else(
            || s.owns_max || s.snapshot.as_ref().is_some_and(|v| v.max_fan == Some(true)),
            |id| id == 77,
        ) {
            "Max fan uses the firmware maximum."
        } else {
            "Boost requests 5,000 RPM on AC power."
        },
    );
    label(
        dc,
        620,
        443,
        14,
        MUTED,
        if s.fan.map_or_else(
            || s.owns_max || s.snapshot.as_ref().is_some_and(|v| v.max_fan == Some(true)),
            |id| id == 77,
        ) {
            "Requires AC and Blade Custom mode."
        } else {
            "Auto returns both fans to firmware control."
        },
    );
    if let Some(end) = s.expires {
        let n = end.saturating_duration_since(Instant::now()).as_secs();
        label(
            dc,
            620,
            520,
            15,
            GREEN,
            &format!("Auto in {}:{:02}", n / 60, n % 60),
        );
    }
}
fn battery(dc: HDC, s: &State) {
    let ex = crate::window::spread(crate::window::POWER).1;
    card(dc, 36, 150, 928 + ex, 425);
    label(dc, 90, 204, 20, GREEN, "Battery health optimizer");
    label(
        dc,
        90,
        258,
        17,
        WHITE,
        "Charging stops when the battery reaches the selected limit.",
    );
    let cap = limit(s);
    let on = cap < 100;
    let c = if on { GREEN } else { MUTED };
    // The slider keeps its size and centers in the wider card.
    crate::window::offset(dc, ex / 2, 0);
    rounded(dc, 90, 382, 820, 8, 4, INPUT);
    rounded(dc, 500, 382, 246, 8, 4, 0x746e66);
    if on {
        let x = 90 + 82 * cap.clamp(50, 80) as i32 / 10;
        rounded(dc, 500, 382, (x - 500).max(1), 8, 4, c);
        rounded(dc, x - 11, 375, 22, 22, 11, c);
    }
    for (x, t) in [(90, "0"), (491, "50"), (737, "80"), (884, "100%")] {
        label(dc, x, 410, 15, MUTED, t);
    }
    crate::window::offset(dc, -(ex / 2), 0);
    let active = s.cap.map_or("Unavailable".into(), |cap| {
        if cap == 100 {
            "Off".into()
        } else {
            format!("{}%", cap)
        }
    });
    label(dc, 90, 481, 16, WHITE, &format!("Active limit   {active}"));
    label(
        dc,
        90,
        510,
        14,
        MUTED,
        "Choose 50% to 80% in 5% steps. Turning this off removes the cap.",
    );
}
#[test]
fn slider_snaps_and_clamps() {
    for i in 0..=6 {
        assert_eq!(slider_value(500 + i * 41), 50 + i as u8 * 5);
    }
    assert_eq!(slider_value(-100), 50);
    assert_eq!(slider_value(999), 80);
}
