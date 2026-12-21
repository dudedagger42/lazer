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
/// Firmware performance profiles, from the public razer-ctl notes for the
/// 0x029F Blade 16 (2023): Balanced 0, Custom 4, Silent 5. Lazer's Boost is
/// Custom with CPU Boost (3) and GPU High (2), as Synapse offers it.
pub const BALANCED: u8 = 0;
pub const CUSTOM: u8 = 4;
pub const SILENT: u8 = 5;
const CPU: u8 = 1;
const GPU: u8 = 2;
const CPU_BOOST: u8 = 3;
const GPU_HIGH: u8 = 2;
/// Sets one fan zone's profile with firmware fan control.
fn profile_write(zone: u8, profile: u8) -> Packet {
    packet(TX, 13, 2, &[1, zone, profile, 0])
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
    /// Firmware profile of fan zone 1, and the CPU and GPU levels in Custom.
    pub profile: u8,
    pub levels: Option<[u8; 2]>,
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
        let modes = [self.mode(1)?, self.mode(2)?];
        Ok(Snapshot {
            rpm: [self.rpm(1)?, self.rpm(2)?],
            manual: [modes[0].manual, modes[1].manual],
            cap: self.cap()?,
            max_fan: self.max_flag().ok(),
            profile: modes[0].profile,
            levels: if modes[0].profile == CUSTOM {
                self.levels().ok()
            } else {
                None
            },
        })
    }
    fn level(&self, cluster: u8) -> Result<u8> {
        Ok(self.0.exchange(packet(TX, 13, 0x87, &[0, cluster, 0]))?[11])
    }
    fn levels(&self) -> Result<[u8; 2]> {
        Ok([self.level(CPU)?, self.level(GPU)?])
    }
    /// Switches the firmware performance profile: SILENT, BALANCED, or CUSTOM
    /// with CPU Boost and GPU High. Every write is read back. Fans return to
    /// firmware control, so a manual fan setting or Max fan must be off first.
    pub fn set_profile(&self, profile: u8) -> Result<()> {
        if ![SILENT, BALANCED, CUSTOM].contains(&profile) {
            return Err("Unsupported performance mode.".into());
        }
        let modes = [self.mode(1)?, self.mode(2)?];
        if modes.iter().any(|m| m.manual) {
            return Err("Select Auto and apply fans before changing the mode.".into());
        }
        if profile != CUSTOM && self.max_flag()? {
            return Err("Max fan needs Boost. Select Auto and apply fans first.".into());
        }
        if profile == CUSTOM && !supply().0 {
            return Err("Connect AC power for Boost.".into());
        }
        let boost = [CPU_BOOST, GPU_HIGH];
        if modes.iter().all(|m| m.profile == profile)
            && (profile != CUSTOM || self.levels()? == boost)
        {
            return Ok(());
        }
        if modes.iter().any(|m| m.profile != profile) {
            for z in [1, 2] {
                self.0.exchange(profile_write(z, profile))?;
            }
            // The 0483 can echo success for a write it ignored; trust a re-read.
            sleep(Duration::from_millis(200));
            for z in [1, 2] {
                let m = self.mode(z)?;
                if m.profile != profile || m.manual {
                    return Err("The Blade did not confirm the new mode. Refresh to check.".into());
                }
            }
        }
        if profile == CUSTOM {
            for (cluster, level) in [(CPU, CPU_BOOST), (GPU, GPU_HIGH)] {
                self.0.exchange(packet(TX, 13, 7, &[1, cluster, level]))?;
            }
            sleep(Duration::from_millis(100));
            if self.levels()? != boost {
                return Err("Custom mode set, but the Boost levels were not confirmed.".into());
            }
        }
        Ok(())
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
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;
    #[derive(Default)]
    struct Fake {
        manual: Cell<[bool; 2]>,
        fail_second: bool,
        cap: Cell<u8>,
        pmc: Cell<u8>,
        writes: Cell<usize>,
        profile: Cell<Option<u8>>,
        levels: Cell<[u8; 2]>,
        /// Every report sent, in order.
        log: std::cell::RefCell<Vec<Packet>>,
    }
    impl Fake {
        fn profile(&self) -> u8 {
            self.profile.get().unwrap_or(4)
        }
    }
    impl Transport for Fake {
        fn exchange(&self, p: Packet) -> Result<Packet> {
            assert_eq!(p[89], crc(&p));
            assert_eq!(p[2], TX);
            self.log.borrow_mut().push(p);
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
                            reply[11] = self.profile();
                            reply[12] = modes[zone] as u8;
                        }
                        2 if p[9] == 1 => {
                            // Profile change: firmware fan control.
                            assert_eq!(p[12], 0);
                            self.profile.set(Some(p[11]));
                        }
                        2 => {
                            assert_eq!(p[11], self.profile());
                            modes[zone] = p[12] == 1;
                            self.manual.set(modes);
                        }
                        7 => {
                            assert_eq!(self.profile(), 4, "levels only in Custom");
                            let mut l = self.levels.get();
                            l[(p[10] - 1) as usize] = p[11];
                            self.levels.set(l);
                        }
                        0x87 => reply[11] = self.levels.get()[zone],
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
    fn profile_switch_is_read_back_and_skips_no_ops() {
        let ec = Controller(Fake::default());
        ec.set_profile(SILENT).unwrap();
        assert_eq!(ec.0.profile(), SILENT);
        assert_eq!(ec.0.writes.get(), 2);
        ec.set_profile(SILENT).unwrap();
        assert_eq!(ec.0.writes.get(), 2, "no-op must not write");
        ec.set_profile(BALANCED).unwrap();
        assert_eq!(ec.0.profile(), BALANCED);
        assert!(ec.set_profile(1).is_err(), "unknown profiles are refused");
        ec.0.manual.set([true, false]);
        assert!(
            ec.set_profile(SILENT).is_err(),
            "manual fans block a change"
        );
        ec.0.manual.set([false; 2]);
        ec.0.pmc.set(2);
        assert!(
            ec.set_profile(SILENT).is_err(),
            "Max fan blocks leaving Custom"
        );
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
    /// A report as hex: everything up to the end of its arguments, then the CRC.
    /// The rest of the 91 bytes must be zero.
    pub(crate) fn hex(p: &Packet) -> String {
        let n = 9 + p[6] as usize;
        assert!(
            p[n..89].iter().all(|&b| b == 0) && p[90] == 0,
            "stray bytes"
        );
        let head: Vec<String> = p[..n].iter().map(|b| format!("{b:02x}")).collect();
        format!("{} | {:02x}", head.join(" "), p[89])
    }
    /// Expected reports below were computed outside Lazer from the Razer
    /// report layout (report ID, status, transaction, 3 bytes remaining and
    /// protocol, size, class, command, arguments, XOR CRC of bytes 3..88).
    fn writes(f: &Fake) -> Vec<String> {
        f.log
            .borrow()
            .iter()
            .filter(|p| p[8] < 0x80)
            .map(hex)
            .collect()
    }
    const READS: [&str; 12] = [
        "00 00 1f 00 00 00 04 0d 82 00 01 00 00 | 8a",
        "00 00 1f 00 00 00 04 0d 82 00 02 00 00 | 89",
        "00 00 1f 00 00 00 03 0d 87 00 01 00 | 88",
        "00 00 1f 00 00 00 03 0d 87 00 02 00 | 8b",
        "00 00 1f 00 00 00 01 07 92 00 | 94",
        "00 00 1f 00 00 00 01 07 8f 00 | 89",
        "00 00 1f 00 00 00 04 0d 81 00 01 00 00 | 89",
        "00 00 1f 00 00 00 04 0d 81 00 02 00 00 | 8a",
        "00 00 1f 00 00 00 04 0d 88 00 01 00 00 | 80",
        "00 00 1f 00 00 00 04 0d 88 00 02 00 00 | 83",
        "00 00 1f 00 00 00 03 0d 07 01 01 03 | 0a",
        "00 00 1f 00 00 00 03 0d 07 01 02 02 | 08",
    ];
    fn reads_are_known(f: &Fake) {
        for p in f.log.borrow().iter().filter(|p| p[8] >= 0x80) {
            assert!(READS.contains(&hex(p).as_str()), "unknown read {}", hex(p));
        }
    }
    #[test]
    fn golden_profile_writes() {
        let ec = Controller(Fake::default());
        ec.set_profile(SILENT).unwrap();
        assert_eq!(
            writes(&ec.0),
            [
                "00 00 1f 00 00 00 04 0d 02 01 01 05 00 | 0e",
                "00 00 1f 00 00 00 04 0d 02 01 02 05 00 | 0d",
            ]
        );
        ec.0.log.borrow_mut().clear();
        ec.set_profile(BALANCED).unwrap();
        assert_eq!(
            writes(&ec.0),
            [
                "00 00 1f 00 00 00 04 0d 02 01 01 00 00 | 0b",
                "00 00 1f 00 00 00 04 0d 02 01 02 00 00 | 08",
            ]
        );
        reads_are_known(&ec.0);
        // Boost's builders (set_profile(CUSTOM) itself needs AC power).
        assert_eq!(
            hex(&profile_write(1, CUSTOM)),
            "00 00 1f 00 00 00 04 0d 02 01 01 04 00 | 0f"
        );
        assert_eq!(
            hex(&profile_write(2, CUSTOM)),
            "00 00 1f 00 00 00 04 0d 02 01 02 04 00 | 0c"
        );
        assert_eq!(hex(&packet(TX, 13, 7, &[1, CPU, CPU_BOOST])), READS[10]);
        assert_eq!(hex(&packet(TX, 13, 7, &[1, GPU, GPU_HIGH])), READS[11]);
    }
    #[test]
    fn golden_fan_and_power_writes() {
        let ec = Controller(Fake::default());
        ec.start(
            [Mode {
                profile: 4,
                manual: false,
            }; 2],
        )
        .unwrap();
        assert_eq!(
            writes(&ec.0),
            [
                "00 00 1f 00 00 00 04 0d 02 00 01 04 01 | 0f",
                "00 00 1f 00 00 00 03 0d 01 01 01 32 | 3d",
                "00 00 1f 00 00 00 04 0d 02 00 02 04 01 | 0c",
                "00 00 1f 00 00 00 03 0d 01 01 02 32 | 3e",
            ]
        );
        ec.0.log.borrow_mut().clear();
        ec.auto().unwrap();
        assert_eq!(
            writes(&ec.0),
            [
                "00 00 1f 00 00 00 04 0d 02 00 01 04 00 | 0e",
                "00 00 1f 00 00 00 04 0d 02 00 02 04 00 | 0d",
            ]
        );
        ec.0.log.borrow_mut().clear();
        ec.set_cap(80).unwrap();
        ec.set_cap(100).unwrap();
        ec.0.pmc.set(0x10);
        ec.write_max(0x10, true, || {}).unwrap();
        assert_eq!(
            writes(&ec.0),
            [
                "00 00 1f 00 00 00 01 07 12 d0 | c4",
                "00 00 1f 00 00 00 01 07 12 50 | 44",
                "00 00 1f 00 00 00 01 07 0f 12 | 1b",
            ]
        );
        reads_are_known(&ec.0);
        let m = Mode {
            profile: 0,
            manual: false,
        };
        assert_eq!(
            hex(&fan_mode(2, m)),
            "00 00 1f 00 00 00 04 0d 02 00 02 00 00 | 09"
        );
    }
    /// Replies with fixed bytes at [11] and [12], one reply per exchange.
    struct Canned(std::cell::RefCell<Vec<[u8; 2]>>);
    impl Transport for Canned {
        fn exchange(&self, p: Packet) -> Result<Packet> {
            let mut r = p;
            let [a, b] = self.0.borrow_mut().remove(0);
            r[11] = a;
            r[12] = b;
            Ok(r)
        }
    }
    fn canned(v: &[[u8; 2]]) -> Controller<Canned> {
        Controller(Canned(std::cell::RefCell::new(v.to_vec())))
    }
    #[test]
    fn mode_and_rpm_parsers() {
        assert_eq!(
            canned(&[[5, 0]]).mode(1).unwrap(),
            Mode {
                profile: 5,
                manual: false
            }
        );
        assert_eq!(
            canned(&[[4, 1]]).mode(2).unwrap(),
            Mode {
                profile: 4,
                manual: true
            }
        );
        assert!(canned(&[[4, 2]]).mode(1).is_err(), "unknown manual flag");
        assert!(canned(&[[6, 0]]).mode(1).is_err(), "unknown profile");
        // Two close readings in a row; the larger one counts.
        assert_eq!(canned(&[[32, 0], [33, 0]]).rpm(1).unwrap(), 3300);
        assert_eq!(canned(&[[0, 0], [0, 0]]).rpm(1).unwrap(), 0);
        // Out of range, or never settling, is an error.
        assert!(
            canned(&[[90, 0], [91, 0], [92, 0], [93, 0]])
                .rpm(1)
                .is_err()
        );
        assert!(
            canned(&[[10, 0], [30, 0], [10, 0], [30, 0]])
                .rpm(1)
                .is_err()
        );
        assert!(canned(&[[0, 0], [2, 0], [0, 0], [2, 0]]).rpm(1).is_err());
        // Charge limit byte: bit 7 on means a limit, else off (100).
        assert_eq!(decode_limit(0xd0), Ok(80));
        assert_eq!(decode_limit(0x50), Ok(100));
        assert!(decode_limit(0x80 | 20).is_err());
        assert_eq!(encode_limit(100, 0xd0), Ok(0x50));
        assert!(encode_limit(42, 0).is_err());
    }
}

#[test]
#[ignore = "Read-only Blade Max Fan query"]
fn max_fan_query() {
    let ec = Controller::connect().unwrap();
    eprintln!("Maximum fan speed enabled: {:?}", ec.max_flag().unwrap());
}
