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
        subtitle: "HYPERSPEED   /   DPI + LIGHTING",
    },
    Target {
        pid: 0x0226,
        name: "Huntsman Elite",
        key: Some("huntsman"),
        zones: ["KEYS", "EDGE", "WRIST REST"],
        subtitle: "KEYBOARD   /   EXPERIMENTAL LIGHTING",
    },
    Target {
        pid: 0x0c00,
        name: "Firefly",
        key: Some("firefly"),
        zones: ["STRIP 1", "STRIP 2", "STRIP 3"],
        subtitle: "MOUSE MAT   /   EXPERIMENTAL LIGHTING",
    },
    Target {
        pid: 0x029f,
        name: "Blade",
        key: Some("blade"),
        zones: ["LEFT", "CENTER", "RIGHT"],
        subtitle: "LAPTOP KEYBOARD   /   EXPERIMENTAL LIGHTING",
    },
    Target {
        pid: 0,
        name: "All supported",
        key: Some("all"),
        zones: ["GROUP 1", "GROUP 2", "GROUP 3"],
        subtitle: "SHARED PALETTE   /   ALL CONNECTED MODELS",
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
fn reports(pid: u16, colors: [u32; 3]) -> Vec<Packet> {
    let tx = transaction(pid);
    let mut result = Vec::new();
    if pid == 0x0c00 {
        // Original Firefly uses a fixed length linear frame.
        let mut data = [0; 50];
        data[1] = 14;
        for i in 0..15 {
            data[2 + 3 * i..5 + 3 * i].copy_from_slice(&colors[i / 5].to_le_bytes()[..3]);
        }
        result.push(packet(tx, 3, 12, &data));
        result.push(packet(tx, 3, 10, &[5, 0]));
    } else {
        let (rows, cols) = if pid == 0x0226 { (9, 22) } else { (6, 16) };
        for row in 0..rows {
            let mut data = vec![0, 0, row, 0, cols - 1];
            for col in 0..cols {
                let zone = if pid == 0x0226 {
                    match row {
                        0..=5 => 0,
                        6 | 7 => 1,
                        _ => 2,
                    }
                } else {
                    col * 3 / cols
                };
                data.extend_from_slice(&colors[zone as usize].to_le_bytes()[..3]);
            }
            result.push(packet(tx, 15, 3, &data));
        }
        let mut mode = [0; 12];
        mode[2] = 8;
        result.push(packet(tx, 15, 2, &mode));
    }
    result
}
fn send(pid: u16, colors: [u32; 3]) -> Result<(), String> {
    if pid == 0x00ab {
        return crate::basilisk::Basilisk::open()?.lighting(colors);
    }
    let d = open(pid)?;
    identify(&d, transaction(pid))?;
    for p in reports(pid, colors) {
        d.send_feature_report(&p).map_err(|e| e.to_string())?;
        sleep(Duration::from_millis(4));
    }
    Ok(())
}
pub fn apply(t: Target, colors: [u32; 3]) -> Result<String, String> {
    if t.pid != 0 {
        send(t.pid, colors).map_err(|e| format!("{}: {e}", t.name))?;
        return Ok(format!(
            "Lighting sent to {}. Check the colors on the device.",
            t.name
        ));
    }
    let devices = crate::devices::scan()?;
    let mut summary = Vec::new();
    for device in &TARGETS[..4] {
        let status = if !devices
            .iter()
            .any(|d| d.id == format!("1532:{:04x}", device.pid))
        {
            "offline"
        } else if send(device.pid, colors).is_ok() {
            "sent"
        } else {
            "failed"
        };
        summary.push(format!("{}: {status}", device.name));
    }
    Ok(summary.join("   /   "))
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
        } else {
            assert_eq!(frames[count - 1][7..12], [15, 2, 0, 0, 8]);
            assert_eq!(frames[0][14..17], [17, 34, 51]);
            if pid == 0x0226 {
                assert_eq!(frames[8][14], 119);
                assert_eq!(frames[6][14], 68)
            } else {
                assert_eq!(frames[0][59], 119);
            }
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
