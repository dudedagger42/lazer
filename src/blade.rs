//! RZ09-0483 only. Commands are serialized on the UI thread with lighting.
use super::{Duration, HidDevice, Packet, crc, identify, open, packet, sleep};
use windows_sys::Win32::System::{Power::*, Registry::*};
type Result<T> = std::result::Result<T, String>;
const PID: u16 = 0x029f;
const TX: u8 = 0x1f;
pub const CAPS: [u8; 8] = [50, 55, 60, 65, 70, 75, 80, 100];

fn supported() -> bool {
    let mut buf = [0u16; 128];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows_sys::w!(r"HARDWARE\DESCRIPTION\System\BIOS"),
            windows_sys::w!("SystemProductName"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    status == 0
        && String::from_utf16_lossy(&buf).trim_end_matches('\0').trim() == "Blade 16 - RZ09-0483"
}
pub fn supply() -> (bool, String) {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return (false, "Power unavailable".into());
    }
    let source = match s.ACLineStatus {
        1 => "Plugged in",
        0 => "On battery",
        _ => "Source unknown",
    };
    let level = if s.BatteryLifePercent <= 100 {
        format!("{}%", s.BatteryLifePercent)
    } else {
        "--".into()
    };
    let charging = if s.BatteryFlag != 255 && s.BatteryFlag & 8 != 0 {
        " / charging"
    } else {
        ""
    };
    (
        s.ACLineStatus == 1,
        format!("{level}  /  {source}{charging}"),
    )
}
fn decode_limit(raw: u8) -> Result<u8> {
    if raw & 128 == 0 {
        return Ok(100);
    }
    let cap = raw & 127;
    if (50..=100).contains(&cap) {
        Ok(cap)
    } else {
        Err("Unexpected charge limit response".into())
    }
}
fn encode_limit(cap: u8, old: u8) -> Result<u8> {
    if !CAPS.contains(&cap) {
        return Err("Invalid charge limit".into());
    }
    if cap == 100 {
        Ok(old & 127)
    } else {
        Ok(cap | 128)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mode {
    profile: u8,
    manual: bool,
}
fn fan_mode(zone: u8, mode: Mode) -> Packet {
    packet(TX, 13, 2, &[0, zone, mode.profile, u8::from(mode.manual)])
}
fn fan_speed(zone: u8) -> Packet {
    packet(TX, 13, 1, &[1, zone, 50])
}
fn allow_boost(ac: bool, rpm: [u16; 2], manual: bool) -> Result<()> {
    if !ac {
        return Err("Connect AC power before starting a boost.".into());
    }
    if manual {
        return Err("Select Auto first. Another manual fan setting is active.".into());
    }
    if rpm.into_iter().any(|r| r >= 5000) {
        return Err(
            "Fans already at or above the boost target. Automatic control retained.".into(),
        );
    }
    Ok(())
}
pub trait Transport {
    fn exchange(&self, p: Packet) -> Result<Packet>;
}
impl Transport for HidDevice {
    fn exchange(&self, p: Packet) -> Result<Packet> {
        // A competing reader can replace the reply. Retry queries only, never writes.
        let query = p[8] & 0x80 != 0;
        for attempt in 0..if query { 6 } else { 4 } {
            if attempt == 0 || (query && attempt % 2 == 0) {
                self.send_feature_report(&p).map_err(|e| e.to_string())?;
            }
            sleep(Duration::from_millis(if query { 5 } else { 15 }));
            let mut r = [0; 91];
            if self.get_feature_report(&mut r).map_err(|e| e.to_string())? != 91 {
                continue;
            }
            // On the 0483 the cap read echoes 00 01 in the remaining-packets field.
            if r[0] != 0
                || r[2] != TX
                || r[5] != 0
                || r[7..9] != p[7..9]
                || r[89] != crc(&r)
                || !(r[3..5] == [0, 0] || (p[7] == 7 && r[3..5] == [0, 1]))
            {
                continue;
            }
            let status = match r[1] {
                0 | 1 => continue,
                2 => Ok(()),
                n => Err(format!("Power request rejected ({n})")),
            };
            {
                status?;
                if p[8] >= 128 && (r[6] != p[6] || (p[7] == 13 && r[10] != p[10])) {
                    continue;
                }
                return Ok(r);
            }
        }
        Err("Controller response unconfirmed. Refresh before retrying.".into())
    }
}
pub struct Controller<T = HidDevice>(T);
impl Controller {
    pub fn connect() -> Result<Self> {
        if !supported() {
            return Err("Power controls require Blade 16 RZ09-0483.".into());
        }
        let d = open(PID)?;
        identify(&d, TX).or_else(|_| identify(&d, TX))?;
        Ok(Self(d))
    }
}
#[derive(Debug)]
pub struct Snapshot {
    pub rpm: [u16; 2],
    pub manual: [bool; 2],
    pub cap: u8,
    pub max_fan: Option<bool>,
}
impl<T: Transport> Controller<T> {
    fn read_fan(&self, zone: u8, cmd: u8) -> Result<[u8; 2]> {
        let r = self.0.exchange(packet(TX, 13, cmd, &[0, zone, 0, 0]))?;
        Ok([r[11], r[12]])
    }
    fn mode(&self, zone: u8) -> Result<Mode> {
        let [profile, flag] = self.read_fan(zone, 0x82)?;
        if flag > 1 || profile > 5 {
            return Err("Unrecognized firmware mode. Fans left unchanged.".into());
        }
        Ok(Mode {
            profile,
            manual: flag == 1,
        })
    }
    fn rpm(&self, zone: u8) -> Result<u16> {
        let mut prev = None;
        for _ in 0..4 {
            let raw = self.read_fan(zone, 0x88)?[0];
            if raw <= 65
                && let Some(last) = prev
                && raw.abs_diff(last) <= 2
                && (raw == 0) == (last == 0)
            {
                return Ok(u16::from(raw.max(last)) * 100);
            }
            prev = Some(raw);
        }
        Err("Unstable fan reading. Refresh to retry.".into())
    }
    fn raw_cap(&self) -> Result<u8> {
        Ok(self.0.exchange(packet(TX, 7, 0x92, &[0]))?[9])
    }
    pub fn cap(&self) -> Result<u8> {
        decode_limit(self.raw_cap()?)
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        Ok(Snapshot {
            rpm: [self.rpm(1)?, self.rpm(2)?],
            manual: [self.mode(1)?.manual, self.mode(2)?.manual],
            cap: self.cap()?,
            max_fan: self.max_flag().ok(),
        })
    }
    pub fn set_cap(&self, cap: u8) -> Result<bool> {
        let old = self.raw_cap()?;
        let new = encode_limit(cap, old)?;
        if decode_limit(old)? == cap {
            return Ok(false);
        }
        self.0.exchange(packet(TX, 7, 0x12, &[new]))?;
        Ok(true)
    }
    // Power Mode Control is shared with unrelated firmware settings. Never
    // construct a replacement byte without a fresh, successful read.
    fn power_control(&self) -> Result<u8> {
        Ok(self.0.exchange(packet(TX, 7, 0x8f, &[0]))?[9])
    }
    fn max_flag(&self) -> Result<bool> {
        Ok(self.power_control()? & 2 != 0)
    }
    pub fn set_max(&self, on: bool, before_write: impl FnOnce()) -> Result<()> {
        if on {
            for z in [1, 2] {
                let m = self.mode(z)?;
                if m.profile != 4 || m.manual {
                    return Err(
                        "Max fan needs Blade firmware Custom mode and automatic fan control."
                            .into(),
                    );
                }
            }
        }
        let old = self.power_control()?;
        if (old & 2 != 0) == on {
            return if on {
                Err("Max fan is already active.".into())
            } else {
                Ok(())
            };
        }
        if on && !supply().0 {
            return Err("Connect AC power for Max fan.".into());
        }
        self.write_max(old, on, before_write)
    }
    fn write_max(&self, old: u8, on: bool, before_write: impl FnOnce()) -> Result<()> {
        let value = if on { old | 2 } else { old & !2 };
        before_write();
        self.0.exchange(packet(TX, 7, 0x0f, &[value]))?;
        if self.power_control()? != value {
            return Err("Max fan change unconfirmed. Check the controller.".into());
        }
        Ok(())
    }
    pub fn auto(&self) -> Result<()> {
        let mut failure = None;
        for z in [1, 2] {
            let restore = || -> Result<()> {
                let current = self.mode(z)?;
                if current.manual {
                    self.0.exchange(fan_mode(
                        z,
                        Mode {
                            manual: false,
                            ..current
                        },
                    ))?;
                    if self.mode(z)?.manual {
                        return Err("Auto unconfirmed".into());
                    }
                }
                Ok(())
            };
            if let Err(e) = restore() {
                failure = Some(e)
            }
        }
        failure.map_or(Ok(()), Err)
    }
    pub fn boost(&self, before_write: impl FnOnce()) -> Result<()> {
        let modes = [self.mode(1)?, self.mode(2)?];
        if self.max_flag()? {
            return Err("Choose Auto before timed boost.".into());
        }
        allow_boost(
            supply().0,
            [self.rpm(1)?, self.rpm(2)?],
            modes.iter().any(|m| m.manual),
        )?;
        before_write();
        self.start(modes)
    }
    fn start(&self, modes: [Mode; 2]) -> Result<()> {
        let run = || -> Result<()> {
            for z in [1, 2] {
                let profile = modes[z as usize - 1].profile;
                self.0.exchange(fan_mode(
                    z,
                    Mode {
                        profile,
                        manual: true,
                    },
                ))?;
                self.0.exchange(fan_speed(z))?;
            }
            for z in [1, 2] {
                if !self.mode(z)?.manual || self.read_fan(z, 0x81)?[0] != 50 {
                    return Err("Fan target not confirmed".into());
                }
            }
            Ok(())
        };
        if let Err(e) = run() {
            return match self.auto() {
                Ok(()) => Err(format!("{e}. Auto restored.")),
                Err(_) => Err(format!(
                    "{e}. Auto unconfirmed. Select Auto and apply again."
                )),
            };
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[derive(Default)]
    struct Fake {
        manual: Cell<[bool; 2]>,
        fail_second: bool,
        cap: Cell<u8>,
        pmc: Cell<u8>,
        writes: Cell<usize>,
    }
    impl Transport for Fake {
        fn exchange(&self, p: Packet) -> Result<Packet> {
            assert_eq!(p[89], crc(&p));
            assert_eq!(p[2], TX);
            let mut reply = p;
            if p[8] < 128 {
                self.writes.set(self.writes.get() + 1);
            }
            match (p[7], p[8]) {
                (7, 0x8f) => reply[9] = self.pmc.get(),
                (7, 0x0f) => self.pmc.set(p[9]),
                (7, 0x92) => reply[9] = self.cap.get(),
                (7, 0x12) => self.cap.set(p[9]),
                (13, cmd) => {
                    let zone = (p[10] - 1) as usize;
                    let mut modes = self.manual.get();
                    match cmd {
                        0x82 => {
                            reply[11] = 4;
                            reply[12] = modes[zone] as u8;
                        }
                        2 => {
                            assert_eq!(p[11], 4);
                            modes[zone] = p[12] == 1;
                            self.manual.set(modes);
                        }
                        1 => {
                            assert!(modes[zone]);
                            assert_eq!(p[9], 1);
                            assert_eq!(p[11], 50);
                            if self.fail_second && zone == 1 {
                                return Err("simulated failure".into());
                            }
                        }
                        0x81 => reply[11] = 50,
                        0x88 => reply[11] = 32,
                        _ => panic!("Unexpected fan request"),
                    }
                }
                _ => panic!("Unexpected write"),
            }
            Ok(reply)
        }
    }
    #[test]
    fn max_fan_updates_only_its_own_bit() {
        let ec = Controller(Fake::default());
        ec.0.pmc.set(0xed);
        ec.write_max(ec.power_control().unwrap(), true, || {})
            .unwrap();
        assert_eq!(ec.power_control(), Ok(0xef));
        ec.0.pmc.set(0xeb);
        ec.set_max(false, || {}).unwrap();
        assert_eq!(ec.power_control(), Ok(0xe9));
        ec.set_max(false, || panic!("No-op must not write"))
            .unwrap();
        assert_eq!(ec.0.writes.get(), 2);
    }
    #[test]
    fn no_writes_on_refresh_or_unchanged_cap() {
        let ec = Controller(Fake::default());
        ec.0.cap.set(0xbc);
        assert_eq!(ec.snapshot().unwrap().cap, 60);
        assert_eq!(ec.set_cap(60), Ok(false));
        assert_eq!(ec.0.writes.get(), 0);
        assert_eq!(ec.set_cap(80), Ok(true));
        assert_eq!(ec.cap(), Ok(80));
        assert_eq!(ec.0.writes.get(), 1);
    }
    #[test]
    fn fan_transaction_preserves_profile_and_rolls_back_both_zones() {
        let modes = [Mode {
            profile: 4,
            manual: false,
        }; 2];
        for fail_second in [true, false] {
            let ec = Controller(Fake {
                fail_second,
                ..Default::default()
            });
            assert_eq!(ec.start(modes).is_err(), fail_second);
            assert_eq!(ec.0.manual.get(), [!fail_second; 2]);
            ec.auto().unwrap();
            assert_eq!(ec.0.manual.get(), [false; 2]);
        }
    }
    #[test]
    fn limit_bytes() {
        assert_eq!(decode_limit(0xbc), Ok(60));
        assert_eq!(encode_limit(80, 0xbc), Ok(0xd0));
        assert_eq!(encode_limit(100, 0xbc), Ok(60));
        assert_eq!(decode_limit(60), Ok(100));
        assert!(encode_limit(81, 0xbc).is_err());
        assert!(decode_limit(0xff).is_err());
    }
    #[test]
    fn boost_guard() {
        assert!(allow_boost(false, [3000; 2], false).is_err());
        assert!(allow_boost(true, [5300, 4000], false).is_err());
        assert!(allow_boost(true, [2000; 2], true).is_err());
        assert!(allow_boost(true, [3000; 2], false).is_ok());
    }
    #[test]
    #[ignore = "read-only Blade 16 power snapshot"]
    fn live_snapshot() {
        let ec = Controller::connect().unwrap();
        println!("{:?} {:?}", supply(), ec.snapshot().unwrap());
    }
}

#[test]
#[ignore = "Read-only Blade Max Fan query"]
fn max_fan_query() {
    let ec = Controller::connect().unwrap();
    eprintln!("Maximum fan speed enabled: {:?}", ec.max_flag().unwrap());
}
