use hidapi::{HidApi, HidDevice};
use std::{thread::sleep, time::Duration};
type Packet = [u8; 91];
fn open(pid: u16) -> Result<HidDevice, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let interface = match pid {
        0x0226 | 0x029f => 2,
        0x0c00 => 0,
        _ => return Err("Unsupported peripheral".into()),
    };
    let mut found = api.device_list().filter(|d| {
        d.vendor_id() == 0x1532
            && d.product_id() == pid
            && d.interface_number() == interface
            && d.usage_page() == 1
            && d.usage() == 2
    });
    let d = found.next().ok_or("Device disconnected")?;
    if found.next().is_some() {
        return Err("Connect just one unit of this model".into());
    }
    d.open_device(&api).map_err(|e| e.to_string())
}
fn crc(p: &Packet) -> u8 {
    p[3..89].iter().fold(0, |a, b| a ^ b)
}
fn packet(tx: u8, class: u8, cmd: u8, args: &[u8]) -> Packet {
    let mut p = [0; 91];
    p[2] = tx;
    p[6] = args.len() as u8;
    p[7] = class;
    p[8] = cmd;
    p[9..9 + args.len()].copy_from_slice(args);
    p[89] = crc(&p);
    p
}

#[derive(Clone, Copy)]
pub struct Target {
    pub pid: u16,
    pub name: &'static str,
    pub key: Option<&'static str>,
    pub zones: [&'static str; 3],
    pub subtitle: &'static str,
}
pub const TARGETS: [Target; 5] = [
    Target {
        pid: 0x00ab,
        name: "Basilisk V3 Pro",
        key: None,
        zones: ["WHEEL", "LOGO", "UNDERGLOW"],
        subtitle: "HyperSpeed mouse",
    },
    Target {
        pid: 0x0226,
        name: "Huntsman Elite",
        key: Some("huntsman"),
        zones: ["KEYS", "EDGE", "WRIST REST"],
        subtitle: "Keyboard   ·   Experimental lighting",
    },
    Target {
        pid: 0x0c00,
        name: "Firefly",
        key: Some("firefly"),
        zones: ["STRIP 1", "STRIP 2", "STRIP 3"],
        subtitle: "Mouse mat   ·   Experimental lighting",
    },
    Target {
        pid: 0x029f,
        name: "Blade",
        key: Some("blade"),
        zones: ["LEFT", "CENTER", "RIGHT"],
        subtitle: "Laptop   ·   Lighting and power",
    },
    Target {
        pid: 0,
        name: "All supported",
        key: Some("all"),
        zones: ["GROUP 1", "GROUP 2", "GROUP 3"],
        subtitle: "Sync lighting across connected devices",
    },
];

fn transaction(pid: u16) -> u8 {
    match pid {
        0x0226 => 0xff,
        0x0c00 => 0x3f,
        0x029f => 0x1f,
        _ => unreachable!(),
    }
}

// Require a well-formed firmware response on the specific Windows interface.
fn identify(d: &HidDevice, tx: u8) -> Result<(), String> {
    d.send_feature_report(&packet(tx, 0, 0x81, &[0; 3]))
        .map_err(|e| e.to_string())?;
    for _ in 0..4 {
        sleep(Duration::from_millis(20));
        let mut r = [0; 91];
        let len = d.get_feature_report(&mut r).map_err(|e| e.to_string())?;
        if len == 91 && r[..6] == [0, 2, tx, 0, 0, 0] && r[7..9] == [0, 0x81] && crc(&r) == r[89] {
            return Ok(());
        }
    }
    Err("Firmware check failed".into())
}
// Use the keyboard's static effect for solid colors. Storage 0 requests
// a volatile change only. Do not persist settings or alter idle timers.
fn native_static(pid: u16, color: u32) -> Packet {
    let [r, g, b, _] = color.to_le_bytes();
    let tx = transaction(pid);
    match pid {
        0x0c00 => packet(tx, 3, 10, &[6, r, g, b]),
        0x0226 => packet(tx, 15, 2, &[0, 5, 1, 0, 0, 1, r, g, b]),
        _ => unreachable!(),
    }
}
fn is_static(pid: u16, colors: [u32; 3]) -> bool {
    matches!(pid, 0x0226 | 0x0c00) && colors == [colors[0]; 3]
}
fn lighting_reply(sent: &Packet, reply: &Packet) -> Option<Result<(), String>> {
    if reply[0] != 0
        || reply[2] != sent[2]
        || reply[3..6] != [0; 3]
        || reply[7..9] != sent[7..9]
        || reply[89] != crc(reply)
    {
        return None;
    }
    if sent[7..9] == [3, 11] && reply[6] == 52 && reply[10] != sent[10] {
        return None;
    }
    match reply[1] {
        0 | 1 => None,
        2 => Some(Ok(())),
        n => Some(Err(format!(
            "Rejected {:02x}/{:02x} (status {n})",
            sent[7], sent[8]
        ))),
    }
}
// Some firmware never acknowledges frame uploads. Still send the activation
// after a missing reply, but distinguish missing replies from success.
pub fn upload(d: &HidDevice, packets: &[Packet]) -> Result<&'static str, String> {
    transfer(d, packets, false)
}

trait LightingIo {
    fn send(&self, packet: &Packet) -> Result<(), String>;
    fn reply(&self, wait_ms: u64) -> Option<Packet>;
}
impl LightingIo for HidDevice {
    fn send(&self, packet: &Packet) -> Result<(), String> {
        self.send_feature_report(packet).map_err(|e| e.to_string())
    }
    fn reply(&self, wait_ms: u64) -> Option<Packet> {
        sleep(Duration::from_millis(wait_ms));
        let mut response = [0; 91];
        (self.get_feature_report(&mut response).ok()? == 91).then_some(response)
    }
}

// Only live custom frames use the fast path. Read every row once to catch
// rejection, but don't stall the whole frame on a missing row echo. A busy
// reply still requires backoff, as does the final activation/commit.
fn transfer(
    io: &impl LightingIo,
    packets: &[Packet],
    streaming: bool,
) -> Result<&'static str, String> {
    let mut confirmed = true;
    for (i, p) in packets.iter().enumerate() {
        io.send(p)?;
        let commit = i + 1 == packets.len();
        let mut matched = false;
        for attempt in 0..3 {
            let delay = if streaming {
                if commit {
                    [3, 5, 10][attempt]
                } else {
                    [1, 2, 4][attempt]
                }
            } else if p[2] == 0x1f {
                15
            } else {
                8
            };
            let Some(r) = io.reply(delay) else { break };
            if let Some(result) = lighting_reply(p, &r) {
                result.map_err(|e| format!("{e} at step {}", i + 1))?;
                matched = true;
                break;
            }
            if streaming && !commit && !(r[1] == 1 && r[2] == p[2] && r[7..9] == p[7..9]) {
                break;
            }
        }
        confirmed &= matched;
    }
    Ok(if confirmed { "accepted" } else { "unconfirmed" })
}

#[cfg(test)]
mod pacing_tests {
    use super::*;
    use std::cell::Cell;
    struct Sim {
        packet: Cell<Packet>,
        elapsed: Cell<u64>,
        sends: Cell<usize>,
        row_status: u8,
        commit_status: u8,
    }
    impl Sim {
        fn new(row_status: u8, commit_status: u8) -> Self {
            Self {
                packet: Cell::new([0; 91]),
                elapsed: Cell::new(0),
                sends: Cell::new(0),
                row_status,
                commit_status,
            }
        }
    }
    impl LightingIo for Sim {
        fn send(&self, p: &Packet) -> Result<(), String> {
            self.sends.set(self.sends.get() + 1);
            self.packet.set(*p);
            Ok(())
        }
        fn reply(&self, wait_ms: u64) -> Option<Packet> {
            self.elapsed.set(self.elapsed.get() + wait_ms);
            let mut r = self.packet.get();
            r[1] = if matches!(r[7..9], [3, 10] | [15, 2]) {
                self.commit_status
            } else {
                self.row_status
            };
            r[89] = crc(&r);
            Some(r)
        }
    }
    #[test]
    fn live_delay_budget() {
        for (pid, normal, live) in [
            (0x029f, 105, 9),
            (0x0226, 80, 12),
            (0x0c00, 16, 4),
            (0x00ab, 30, 4),
        ] {
            let packets = if pid == 0x00ab {
                crate::basilisk::lighting_reports([1, 2, 3]).to_vec()
            } else {
                frames(pid, [1, 2, 3])
            };
            for (streaming, expected) in [(false, normal), (true, live)] {
                let io = Sim::new(2, 2);
                assert_eq!(transfer(&io, &packets, streaming), Ok("accepted"));
                assert_eq!(io.elapsed.get(), expected);
                assert_eq!(io.sends.get(), packets.len());
            }
        }
    }
    #[test]
    fn live_reports_missing_and_rejected_frames() {
        let packets = frames(0x029f, [1, 2, 3]);
        for (row, commit, elapsed) in [(0, 2, 9), (2, 0, 24), (1, 2, 45)] {
            let io = Sim::new(row, commit);
            assert_eq!(transfer(&io, &packets, true), Ok("unconfirmed"));
            assert_eq!(io.elapsed.get(), elapsed);
            assert_eq!(io.sends.get(), 7);
        }
        for (row, commit, sends) in [(3, 2, 1), (2, 3, 7)] {
            let io = Sim::new(row, commit);
            assert!(transfer(&io, &packets, true).is_err());
            assert_eq!(io.sends.get(), sends);
        }
    }
}
fn reports(pid: u16, colors: [u32; 3]) -> Vec<Packet> {
    if is_static(pid, colors) {
        return vec![native_static(pid, colors[0])];
    }
    frames(pid, colors)
}
/// Which of the three Base lighting zones a device's LED belongs to, by its
/// index within the device. The mouse's three LEDs are its three zones.
pub fn zone(pid: u16, index: usize) -> usize {
    match pid {
        0x0c00 => index / 5,
        0x029f => (index % 16) * 3 / 16,
        0x0226 => match index / 22 {
            0..=5 => 0,
            6 | 7 => 1,
            _ => 2,
        },
        _ => index.min(2),
    }
}
fn frames(pid: u16, colors: [u32; 3]) -> Vec<Packet> {
    pixel_frames(pid, |index| colors[zone(pid, index)])
}
// Each board's frame layout is identical for Base and Advanced. Only
// the lookup for a particular LED's color changes between the two views.
fn pixel_frames(pid: u16, color: impl Fn(usize) -> u32) -> Vec<Packet> {
    let tx = transaction(pid);
    let mut result = Vec::new();
    if pid == 0x0c00 {
        // Original Firefly uses a fixed length linear frame.
        let mut data = [0; 50];
        data[1] = 14;
        for i in 0..15 {
            data[2 + 3 * i..5 + 3 * i].copy_from_slice(&color(i).to_le_bytes()[..3]);
        }
        result.push(packet(tx, 3, 12, &data));
        result.push(packet(tx, 3, 10, &[5, 0]));
    } else {
        // The Blade acknowledges extended effects without lighting the keys.
        // Use the standard 6 x 16 keyboard matrix and a single custom commit.
        if pid == 0x029f {
            for row in 0..6 {
                let mut data = [0; 52];
                data[..4].copy_from_slice(&[0xff, row, 0, 15]);
                for col in 0..16 {
                    data[4 + 3 * col..7 + 3 * col]
                        .copy_from_slice(&color(usize::from(row) * 16 + col).to_le_bytes()[..3]);
                }
                result.push(packet(tx, 3, 11, &data));
            }
            result.push(packet(tx, 3, 10, &[5, 0]));
            return result;
        }
        for row in 0..9 {
            let mut data = vec![0, 0, row, 0, 21];
            for col in 0..22 {
                data.extend_from_slice(&color(usize::from(row) * 22 + col).to_le_bytes()[..3]);
            }
            result.push(packet(tx, 15, 3, &data));
        }
        let mut mode = [0; 12];
        mode[2] = 8;
        result.push(packet(tx, 15, 2, &mode));
    }
    result
}
fn send(pid: u16, colors: [u32; 3]) -> Result<&'static str, String> {
    if pid == 0x00ab {
        return crate::basilisk::Basilisk::open()?.lighting(colors);
    }
    let d = open(pid)?;
    identify(&d, transaction(pid))?;
    match upload(&d, &reports(pid, colors)) {
        Err(e) if is_static(pid, colors) && e.starts_with("Rejected") => {
            // Use the custom format only on explicit refusal, never on timeout.
            match upload(&d, &frames(pid, colors))? {
                "accepted" => Ok("frame accepted"),
                _ => Ok("unconfirmed"),
            }
        }
        other => other,
    }
}
fn rgb_label(colors: [u32; 3]) -> String {
    if colors != [colors[0]; 3] {
        return "Zones".into();
    }
    let [r, g, b, _] = colors[0].to_le_bytes();
    format!("#{r:02X}{g:02X}{b:02X}")
}
pub struct BladeReader(HidDevice);
impl BladeReader {
    pub fn connect() -> Result<Self, String> {
        open(0x029f).map(Self)
    }
    pub fn brightness(&self) -> Result<u8, String> {
        let query = packet(0x1f, 3, 0x83, &[1, 5, 0]);
        self.0
            .send_feature_report(&query)
            .map_err(|e| e.to_string())?;
        sleep(Duration::from_millis(15));
        let mut r = [0; 91];
        if self
            .0
            .get_feature_report(&mut r)
            .map_err(|e| e.to_string())?
            == 91
            && lighting_reply(&query, &r) == Some(Ok(()))
            && r[9..11] == [1, 5]
        {
            return Ok(r[11]);
        }
        Err("No valid backlight reading".into())
    }
}

pub struct Applied {
    pub message: String,
    pub blade: bool,
}
pub fn apply(t: Target, colors: [u32; 3]) -> Result<Applied, String> {
    let label = rgb_label(colors);
    if t.pid != 0 {
        let status = send(t.pid, colors).map_err(|e| format!("{}: {e}", t.name))?;
        return Ok(Applied {
            blade: t.pid == 0x029f,
            message: format!(
                "{}   {label}   /   {status}. Check visible lighting.",
                t.name
            ),
        });
    }
    let mut result = apply_scene([colors; 4])?;
    result.message = format!("{label}   |   {}", result.message);
    Ok(result)
}
pub fn apply_scene(scene: [[u32; 3]; 4]) -> Result<Applied, String> {
    apply_group(|i, pid| send(pid, scene[i]))
}

fn split_pixels(colors: &[u32]) -> Result<[&[u32]; 4], String> {
    if colors.len() != 312 || colors.iter().any(|&c| c > 0xffffff) {
        return Err("Expected 312 RGB colors. No changes sent.".into());
    }
    Ok([
        &colors[..3],
        &colors[3..201],
        &colors[201..216],
        &colors[216..],
    ])
}

pub fn apply_pixels(colors: &[u32]) -> Result<Applied, String> {
    let groups = split_pixels(colors)?;
    apply_group(|i, pid| {
        let pixels = groups[i];
        if pid == 0x00ab {
            return send(pid, [pixels[0], pixels[1], pixels[2]]);
        }
        // Keep the existing native solid-color path and rejection fallback.
        if pixels.iter().all(|&c| c == pixels[0]) {
            return send(pid, [pixels[0]; 3]);
        }
        let d = open(pid)?;
        identify(&d, transaction(pid))?;
        upload(&d, &pixel_frames(pid, |index| pixels[index]))
    })
}

// Open lazily on the output thread. Only send volatile custom frames.
pub fn live_sender(device: usize) -> impl FnMut(&[u32]) -> Result<&'static str, String> {
    let pid = TARGETS[device].pid;
    let mut handle = None;
    move |colors| {
        if handle.is_none() {
            let d = if device == 0 {
                crate::basilisk::Basilisk::open()?.into_lighting_handle()?
            } else {
                let d = open(pid)?;
                identify(&d, transaction(pid))?;
                d
            };
            handle = Some(d);
        }
        let d = handle.as_ref().unwrap();
        let result = if device == 0 {
            transfer(
                d,
                &crate::basilisk::lighting_reports([colors[0], colors[1], colors[2]]),
                true,
            )
        } else {
            transfer(d, &pixel_frames(pid, |index| colors[index]), true)
        };
        if result.is_err() {
            // Reopen on the next frame in case the handle went stale.
            handle = None;
        }
        result
    }
}

fn apply_group(
    write: impl Fn(usize, u16) -> Result<&'static str, String>,
) -> Result<Applied, String> {
    let devices = crate::devices::scan()?;
    let mut summary = Vec::new();
    let mut blade = false;
    for (i, device) in TARGETS[..4].iter().enumerate() {
        let status = if !devices
            .iter()
            .any(|d| d.id == format!("1532:{:04x}", device.pid))
        {
            "offline"
        } else {
            match write(i, device.pid) {
                Ok(status) => {
                    blade |= device.pid == 0x029f;
                    status
                }
                Err(e) => {
                    #[cfg(test)]
                    println!("{} {e}", device.name);
                    if e.starts_with("Rejected") {
                        "rejected"
                    } else {
                        "failed"
                    }
                }
            }
        };
        summary.push(format!("{}: {status}", device.name));
    }
    Ok(Applied {
        blade,
        message: summary.join("  /  "),
    })
}

#[test]
fn studio_packets_preserve_each_led() {
    let colors: Vec<u32> = (0..312).map(|i| 0x321000 + i).collect();
    let groups = split_pixels(&colors).unwrap();
    assert_eq!(groups[0], &colors[..3]);
    for (index, start, pid, rows, cols, offset) in [
        (1, 3, 0x0226, 9, 22, 14),
        (2, 201, 0x0c00, 1, 15, 11),
        (3, 216, 0x029f, 6, 16, 13),
    ] {
        let packets = pixel_frames(pid, |i| groups[index][i]);
        assert_eq!(packets.len(), rows + 1);
        assert_eq!(packets[rows], frames(pid, [0; 3])[rows]);
        for (row, p) in packets[..rows].iter().enumerate() {
            assert_eq!(p[89], crc(p));
            for col in 0..cols {
                let c = colors[start + row * cols + col];
                let n = offset + 3 * col;
                assert_eq!(&p[n..n + 3], &c.to_le_bytes()[..3]);
            }
        }
    }
    assert!(split_pixels(&colors[..311]).is_err());
    assert!(split_pixels(&[0x1000000; 312]).is_err());
}

#[test]
fn frame_layout() {
    let palette = [0x332211, 0x665544, 0x998877];
    for (pid, count) in [(0x0226, 10), (0x029f, 7), (0x0c00, 2)] {
        let frames = reports(pid, palette);
        assert_eq!(frames.len(), count);
        for p in &frames {
            assert_eq!(p[89], crc(p));
            assert!(p[6] <= 80);
        }
        if pid == 0x0c00 {
            assert_eq!(frames[0][9..14], [0, 14, 17, 34, 51]);
            assert_eq!(frames[0][53..56], [119, 136, 153]);
            assert_eq!(frames[1][7..11], [3, 10, 5, 0]);
        } else if pid == 0x029f {
            for (row, p) in frames[..6].iter().enumerate() {
                assert_eq!(p[6..13], [52, 3, 11, 255, row as u8, 0, 15]);
                assert_eq!(p[13..31], [17, 34, 51].repeat(6));
                assert_eq!(p[31..46], [68, 85, 102].repeat(5));
                assert_eq!(p[46..61], [119, 136, 153].repeat(5));
            }
            assert_eq!(frames[6][6..11], [2, 3, 10, 5, 0]);
        } else {
            assert_eq!(frames[count - 1][7..12], [15, 2, 0, 0, 8]);
            assert_eq!(frames[0][14..17], [17, 34, 51]);
            assert_eq!(frames[8][14], 119);
            assert_eq!(frames[6][14], 68);
        }
    }
}
#[test]
#[ignore = "read-only firmware queries for the three additional peripherals"]
fn live_probe() {
    for t in &TARGETS[1..4] {
        identify(&open(t.pid).unwrap(), transaction(t.pid)).unwrap();
        println!("{} answered", t.name);
    }
}

#[test]
#[ignore = "read-only keyboard backlight levels"]
fn live_backlight() {
    for pid in [0x029f, 0x0226] {
        let d = open(pid).unwrap();
        for store in [0, 1] {
            let tx = transaction(pid);
            let p = packet(tx, 15, 0x84, &[store, 5, 0]);
            d.send_feature_report(&p).unwrap();
            sleep(Duration::from_millis(40));
            let mut r = [0; 91];
            assert_eq!(d.get_feature_report(&mut r).unwrap(), 91);
            assert_eq!(r[89], crc(&r));
            assert_eq!(r[7..9], [15, 0x84]);
            println!(
                "{pid:x} storage {store} status {} led {} brightness {}",
                r[1], r[10], r[11]
            );
        }
    }
}

#[test]
fn huntsman_solid_color_uses_volatile_effect() {
    let frames = reports(0x0226, [0x563412; 3]);
    assert_eq!(frames.len(), 1);
    let mut p = frames[0];
    assert_eq!(p[6..18], [9, 15, 2, 0, 5, 1, 0, 0, 1, 0x12, 0x34, 0x56]);
    assert_eq!(p[89], crc(&p));
    p[1] = 1;
    assert!(lighting_reply(&frames[0], &p).is_none());
    p[1] = 2;
    assert_eq!(lighting_reply(&frames[0], &p), Some(Ok(())));
    p[1] = 3;
    assert!(lighting_reply(&frames[0], &p).unwrap().is_err());
    p[89] ^= 1;
    assert!(lighting_reply(&frames[0], &p).is_none());
}
#[test]
fn solid_rgb_repeated_in_every_strip_and_key() {
    for (pid, rows, offset, count) in [
        (0x029f, 6, 13, 16),
        (0x0226, 9, 14, 22),
        (0x0c00, 1, 11, 15),
    ] {
        for p in frames(pid, [0x563412; 3]).iter().take(rows) {
            assert_eq!(
                p[offset..offset + count * 3],
                [0x12, 0x34, 0x56].repeat(count)
            );
        }
    }
}

#[test]
fn rejects_unrelated_reply() {
    let p = native_static(0x0226, 255);
    let mut reply = packet(0xff, 0x0f, 3, &[0; 3]);
    reply[1] = 2;
    assert!(lighting_reply(&p, &reply).is_none());
    assert_eq!(rgb_label([255; 3]), "#FF0000");
}

#[test]
fn primary_colors_use_native_rgb_order() {
    for c in [0xff, 0xff00, 0xff0000, 0x123456] {
        for pid in [0x0226, 0x0c00] {
            let commands = reports(pid, [c; 3]);
            assert_eq!(commands.len(), 1);
            let p = commands[0];
            let end = 9 + p[6] as usize;
            assert_eq!(&p[end - 3..end], &c.to_le_bytes()[..3]);
            assert_eq!(p[89], crc(&p));
            if pid == 0x0c00 {
                assert_eq!(&p[6..10], &[4, 3, 10, 6])
            } else {
                assert_eq!(&p[6..15], &[9, 15, 2, 0, 5, 1, 0, 0, 1])
            }
        }
    }
}

#[test]
#[ignore = "read-only Blade keyboard state"]
fn blade_state() {
    let d = open(0x029f).unwrap();
    for (class, cmd, args) in [
        (0, 0x84, &[0u8, 0][..]),
        (3, 0x80, &[1, 5, 0]),
        (3, 0x83, &[1, 5, 0]),
        (15, 0x84, &[0, 5, 0]),
        (15, 0x84, &[1, 5, 0]),
    ] {
        d.send_feature_report(&packet(0x1f, class, cmd, args))
            .unwrap();
        sleep(Duration::from_millis(40));
        let mut r = [0; 91];
        assert_eq!(d.get_feature_report(&mut r).unwrap(), 91);
        assert_eq!(r[89], crc(&r));
        assert_eq!(r[7..9], [class, cmd]);
        println!(
            "{class:x}:{cmd:x} status {} values {:02x?}",
            r[1],
            &r[9..9 + args.len()]
        );
    }
}

pub mod blade;
#[test]
fn golden_static_and_identify_reports() {
    // Expected bytes computed outside Lazer from the Razer report layout.
    use blade::tests::hex;
    assert_eq!(
        hex(&native_static(0x0c00, 0x0000ff)),
        "00 00 3f 00 00 00 04 03 0a 06 ff 00 00 | f4"
    );
    assert_eq!(
        hex(&native_static(0x0226, 0xff0000)),
        "00 00 ff 00 00 00 09 0f 02 00 05 01 00 00 01 00 00 ff | fe"
    );
    assert_eq!(
        hex(&packet(0x1f, 0, 0x81, &[0; 3])),
        "00 00 1f 00 00 00 03 00 81 00 00 00 | 82"
    );
}
#[test]
fn reply_parser() {
    let sent = native_static(0x0c00, 0x00ff00);
    let reply = |status: u8, edit: &dyn Fn(&mut Packet)| {
        let mut r = sent;
        r[1] = status;
        edit(&mut r);
        r[89] = crc(&r);
        r
    };
    let none = |_: &mut Packet| {};
    assert_eq!(lighting_reply(&sent, &reply(2, &none)), Some(Ok(())));
    assert!(matches!(
        lighting_reply(&sent, &reply(3, &none)),
        Some(Err(_))
    ));
    assert!(matches!(
        lighting_reply(&sent, &reply(5, &none)),
        Some(Err(_))
    ));
    // Busy (1) or not yet processed (0): keep waiting.
    assert_eq!(lighting_reply(&sent, &reply(1, &none)), None);
    assert_eq!(lighting_reply(&sent, &reply(0, &none)), None);
    // Someone else's reply: another transaction, command or class.
    assert_eq!(lighting_reply(&sent, &reply(2, &|r| r[2] = 0x1f)), None);
    assert_eq!(lighting_reply(&sent, &reply(2, &|r| r[8] = 0x0b)), None);
    assert_eq!(lighting_reply(&sent, &reply(2, &|r| r[3] = 1)), None);
    // Corrupt CRC.
    let mut bad = reply(2, &none);
    bad[89] ^= 1;
    assert_eq!(lighting_reply(&sent, &bad), None);
}
