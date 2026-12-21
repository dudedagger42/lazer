//! Razer Basilisk V3 Pro HyperSpeed (1532:00ab). See README for wire references.
//! Offset zero is the HID report ID. All protocol offsets start one byte later.
use hidapi::{HidApi, HidDevice};
use std::{thread::sleep, time::Duration};

type Report = [u8; 91];
const READ: u8 = 0x85;
const SET: u8 = 0x05;

fn checksum(packet: &Report) -> u8 {
    packet[3..89].iter().fold(0, |sum, b| sum ^ b)
}
fn request(value: Option<u16>) -> Report {
    let mut packet = [0; 91];
    packet[2] = 0x1f;
    packet[6] = 7;
    packet[7] = 4;
    packet[8] = READ;
    // Argument zero stays zero for volatile (no-store) changes.
    if let Some(dpi) = value {
        packet[8] = SET;
        packet[10..12].copy_from_slice(&dpi.to_be_bytes());
        packet[12..14].copy_from_slice(&dpi.to_be_bytes());
    }
    packet[89] = checksum(&packet);
    packet
}

fn matches_reply(p: &Report, class: u8, cmd: u8) -> bool {
    p[0] == 0
        && p[2] == 0x1f
        && p[3..6] == [0; 3]
        && p[7] == class
        && p[8] == cmd
        && p[89] == checksum(p)
}

fn exchange(mouse: &HidDevice, value: Option<u16>) -> Result<Report, String> {
    transact(mouse, request(value))
}
fn transact(mouse: &HidDevice, packet: Report) -> Result<Report, String> {
    mouse
        .send_feature_report(&packet)
        .map_err(|e| format!("Basilisk request failed: {e}"))?;
    // Poll only for a reply to this explicit action. Never resend a write.
    for _ in 0..8 {
        sleep(Duration::from_millis(15));
        let mut reply = [0; 91];
        let count = mouse
            .get_feature_report(&mut reply)
            .map_err(|e| format!("Basilisk response failed: {e}"))?;
        if count != reply.len() || !matches_reply(&reply, packet[7], packet[8]) {
            continue;
        }
        match reply[1] {
            0 | 1 => continue,
            2 => return Ok(reply),
            4 => return Err("Receiver timed out. Wake the mouse and check wireless mode.".into()),
            n => return Err(format!("Basilisk rejected the request (status {n}).")),
        }
    }
    Err("No matching device response. Wake the mouse and close conflicting device software.".into())
}

fn decode(p: &Report) -> Result<(u16, u16), String> {
    let x = u16::from_be_bytes([p[10], p[11]]);
    let y = u16::from_be_bytes([p[12], p[13]]);
    if !(100..=30000).contains(&x) || !(100..=30000).contains(&y) {
        return Err("Invalid DPI response. No further commands sent.".into());
    }
    Ok((x, y))
}

// One row of 13 RGB LEDs. The strip occupies the last eleven columns.
// The HID report ID accounts for the extra byte before the protocol header.
pub fn lighting_reports(colors: [u32; 3]) -> [Report; 2] {
    let mut frame = [0; 91];
    frame[2] = 0x1f;
    frame[6..9].copy_from_slice(&[44, 0x0f, 3]);
    frame[13] = 12;
    for (i, led) in frame[14..53].as_chunks_mut::<3>().0.iter_mut().enumerate() {
        // Win32 COLORREF stores red in the low byte.
        led.copy_from_slice(&colors[i.min(2)].to_le_bytes()[..3]);
    }
    frame[89] = checksum(&frame);
    let mut activate = [0; 91];
    activate[2] = 0x1f;
    activate[6..9].copy_from_slice(&[12, 0x0f, 2]);
    activate[11] = 8;
    activate[89] = checksum(&activate);
    [frame, activate]
}

#[test]
fn zone_order_and_activation() {
    let [frame, mode] = lighting_reports([0x030201, 0x060504, 0x090807]);
    assert_eq!(
        &frame[6..20],
        &[44, 15, 3, 0, 0, 0, 0, 12, 1, 2, 3, 4, 5, 6]
    );
    assert_eq!(&frame[20..53], &[7, 8, 9].repeat(11));
    assert_eq!(&mode[6..12], &[12, 15, 2, 0, 0, 8]);
    for p in [frame, mode] {
        assert_eq!(p[89], checksum(&p));
    }
}

pub struct Basilisk(HidDevice);
impl Basilisk {
    pub fn open() -> Result<Self, String> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let mut candidates = api.device_list().filter(|d| {
            d.vendor_id() == 0x1532
                && d.product_id() == 0x00ab
                && d.interface_number() == 0
                && d.usage_page() == 1
                && d.usage() == 2
        });
        let info = candidates
            .next()
            .ok_or("Connect a Basilisk V3 Pro HyperSpeed receiver (1532:00ab).")?;
        if candidates.next().is_some() {
            return Err("Connect just one Basilisk V3 Pro receiver.".into());
        }
        info.open_device(&api)
            .map(Self)
            .map_err(|e| format!("Cannot open Basilisk: {e}"))
    }
    pub fn into_lighting_handle(self) -> Result<HidDevice, String> {
        self.read()?;
        Ok(self.0)
    }
    pub fn lighting(&self, colors: [u32; 3]) -> Result<&'static str, String> {
        self.read()?;
        crate::peripheral::upload(&self.0, &lighting_reports(colors))
    }
    pub fn read(&self) -> Result<(u16, u16), String> {
        decode(&exchange(&self.0, None)?)
    }
    pub fn apply(&self, dpi: u16) -> Result<String, String> {
        validate(dpi)?;
        exchange(&self.0, Some(dpi)).map_err(|e| format!("Change unconfirmed. {e}"))?;
        let (x, y) = self.read().map_err(|e| format!("Change unverified. {e}"))?;
        if (x, y) != (dpi, dpi) {
            return Err(format!("Requested {dpi} DPI. Mouse reports X {x}, Y {y}."));
        }
        Ok(format!(
            "Basilisk V3 Pro confirmed {dpi} DPI on both axes. Temporary setting."
        ))
    }
}
pub fn validate(dpi: u16) -> Result<(), String> {
    if (100..=30000).contains(&dpi) && dpi.is_multiple_of(50) {
        Ok(())
    } else {
        Err("Use 100 to 30000 DPI in steps of 50.".into())
    }
}

#[cfg(test)]
mod tests {
    fn hex(p: &Report) -> String {
        let n = 9 + p[6] as usize;
        assert!(p[n..89].iter().all(|&b| b == 0) && p[90] == 0);
        let head: Vec<String> = p[..n].iter().map(|b| format!("{b:02x}")).collect();
        format!("{} | {:02x}", head.join(" "), p[89])
    }
    #[test]
    fn golden_dpi_reports() {
        // Expected bytes computed outside Lazer from the Razer report layout.
        assert_eq!(
            hex(&request(None)),
            "00 00 1f 00 00 00 07 04 85 00 00 00 00 00 00 00 | 86"
        );
        assert_eq!(
            hex(&request(Some(1600))),
            "00 00 1f 00 00 00 07 04 05 00 06 40 06 40 00 00 | 06"
        );
    }
    #[test]
    fn dpi_reply_parser() {
        let mut r = request(Some(800));
        r[1] = 2;
        r[89] = checksum(&r);
        assert!(matches_reply(&r, 4, 5));
        assert_eq!(decode(&r), Ok((800, 800)));
        assert!(!matches_reply(&r, 4, 0x85), "a reply to another command");
        let mut x = r;
        x[10] = 0;
        x[11] = 50;
        x[89] = checksum(&x);
        assert!(decode(&x).is_err(), "DPI below 100");
        x[89] ^= 1;
        assert!(!matches_reply(&x, 4, 5), "bad checksum");
        x = r;
        x[2] = 0x3f;
        x[89] = checksum(&x);
        assert!(!matches_reply(&x, 4, 5), "another transaction id");
    }

    use super::*;
    #[test]
    fn volatile_frames() {
        assert_eq!(request(None)[89], 0x86);
        let p = request(Some(1600));
        assert_eq!(&p[6..16], &[7, 4, 5, 0, 6, 64, 6, 64, 0, 0]);
        assert_eq!(p[89], 6);
        assert_eq!(decode(&p), Ok((1600, 1600)));
    }
    #[test]
    fn reject_foreign_and_corrupt_frames() {
        let mut p = request(None);
        p[1] = 2;
        assert!(matches_reply(&p, 4, READ));
        assert!(!matches_reply(&p, 4, SET));
        assert!(decode(&p).is_err());
        p[10] = 1;
        assert!(!matches_reply(&p, 4, READ));
        p[89] = checksum(&p);
        p[2] = 0x1e;
        assert!(!matches_reply(&p, 4, READ));
    }
    #[test]
    fn limits() {
        for n in [0, 99, 101, 30050] {
            assert!(validate(n).is_err())
        }
        for n in [100, 1600, 30000] {
            assert!(validate(n).is_ok())
        }
    }
    #[test]
    #[ignore = "requires a connected Basilisk V3 Pro receiver"]
    fn live_read() {
        println!("DPI {:?}", Basilisk::open().unwrap().read().unwrap());
    }
}

#[test]
#[ignore = "read receiver hardware brightness"]
fn live_brightness() {
    let mouse = Basilisk::open().unwrap();
    for (led, name) in [(1, "wheel"), (4, "logo")] {
        let mut q = [0; 91];
        q[2] = 0x1f;
        q[6..11].copy_from_slice(&[3, 15, 0x84, 0, led]);
        q[89] = checksum(&q);
        let reply = transact(&mouse.0, q).unwrap();
        assert_eq!(&reply[9..11], &[0, led]);
        println!("{name}: {} / 255", reply[11]);
    }
}
