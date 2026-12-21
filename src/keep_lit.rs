//! Blade 16 idle fade workaround. No profile writes, frame replay or driver mode.
use crate::{peripheral::BladeReader, set};
use std::cell::RefCell;
use windows_sys::Win32::{
    Foundation::HWND,
    System::{Power::*, RemoteDesktop::*, SystemServices::GUID_SESSION_DISPLAY_STATUS},
    UI::WindowsAndMessaging::*,
};

pub const TIMER: usize = 2;
#[derive(Default)]
struct State {
    notify: HPOWERNOTIFY,
    session_registered: bool,
    locked: bool,
    display_off: bool,
    suspended: bool,
    active: bool,
    disabled: bool,
    reader: Option<BladeReader>,
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
impl State {
    fn running(&self) -> bool {
        self.active && !self.locked && !self.display_off && !self.suspended
    }
}
pub fn enabled() -> bool {
    STATE.with_borrow(|s| s.active)
}
pub fn init(w: HWND) {
    unsafe {
        let notify = RegisterPowerSettingNotification(
            w,
            &GUID_SESSION_DISPLAY_STATUS,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );
        let session_registered = WTSRegisterSessionNotification(w, NOTIFY_FOR_THIS_SESSION) != 0;
        STATE.with_borrow_mut(|s| {
            s.notify = notify;
            s.session_registered = session_registered;
        });
    }
}
fn update(w: HWND, change: impl FnOnce(&mut State)) {
    let (caption, error) = STATE.with_borrow_mut(|s| {
        change(s);
        let mut error = false;
        unsafe {
            KillTimer(w, TIMER);
            if s.running()
                && (s.notify == 0 || !s.session_registered || SetTimer(w, TIMER, 3000, None) == 0)
            {
                s.active = false;
                error = true;
            }
        }
        if !s.running() {
            s.reader = None;
        }
        (
            if s.running() {
                "Keep Blade lit: On"
            } else if s.active {
                "Keep Blade lit: Paused"
            } else {
                "Keep Blade lit: Off"
            },
            error,
        )
    });
    set(w, 38, caption);
    if error {
        set(
            w,
            10,
            "Keep Blade lit unavailable. Windows notification or timer setup failed.",
        );
    }
}
pub fn toggle(w: HWND) {
    set(
        w,
        10,
        if enabled() {
            "Blade idle fade allowed for this session."
        } else {
            "Keep Lazer open. Reads Blade brightness every 3 seconds while unlocked and awake."
        },
    );
    update(w, |s| {
        s.active = !s.active;
        s.disabled = !s.active;
    });
}
pub fn applied(w: HWND, lit: bool) {
    update(w, |s| s.active = lit && !s.disabled);
}
pub fn tick(w: HWND) {
    let result = STATE.with_borrow_mut(|s| -> Result<(), String> {
        if s.running() {
            if s.reader.is_none() {
                s.reader = Some(BladeReader::connect()?);
            }
            if let Some(reader) = &s.reader {
                reader.brightness()?;
            }
        }
        Ok(())
    });
    if let Err(err) = result {
        update(w, |s| s.active = false);
        set(
            w,
            10,
            &format!("Keep Blade lit stopped: {err}. Click the toggle to retry."),
        );
    }
}
pub fn session(w: HWND, event: u32) {
    match event {
        WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT => update(w, |s| s.locked = true),
        WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT => update(w, |s| s.locked = false),
        _ => {}
    }
}
pub fn suspend(w: HWND, value: bool) {
    update(w, |s| s.suspended = value);
}
pub unsafe fn display(w: HWND, lparam: isize) {
    // Windows provides a variable-length structure for this notification.
    let event = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
    let g = event.PowerSetting;
    let expected = GUID_SESSION_DISPLAY_STATUS;
    if g.data1 == expected.data1
        && g.data2 == expected.data2
        && g.data3 == expected.data3
        && g.data4 == expected.data4
        && event.DataLength == 4
    {
        update(w, |s| s.display_off = event.Data[0] == 0);
    }
}
pub fn close(w: HWND) {
    let state = STATE.take();
    unsafe {
        KillTimer(w, TIMER);
        if state.notify != 0 {
            UnregisterPowerSettingNotification(state.notify);
        }
        if state.session_registered {
            WTSUnRegisterSessionNotification(w);
        }
    }
}
#[test]
fn only_while_active_and_visible() {
    let mut s = State::default();
    assert!(!s.running());
    s.active = true;
    assert!(s.running());
    s.locked = true;
    assert!(!s.running());
    s.suspended = true;
    s.locked = false;
    assert!(!s.running());
    s.display_off = true;
    s.suspended = false;
    assert!(!s.running());
    s.display_off = false;
    assert!(s.running());
}
