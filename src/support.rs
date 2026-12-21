//! "Device missing?" support report: everything needed to add a device.
//! Enumeration only; nothing is sent to any device.

use crate::peripheral::TARGETS;
use lazer_core::devices;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Writes the report, shows it in Explorer and says where to send it.
pub fn write(w: HWND) -> Result<PathBuf, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (date, stamp) = utc(now);
    let text = build(&date);
    let name = format!("lazer-support-{stamp}.txt");
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(home).join("Desktop"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Lazer"));
    }
    let mut last = "No folder to save the report in".to_string();
    for dir in dirs {
        let path = dir.join(&name);
        let saved = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &text));
        match saved {
            Ok(()) => {
                let args = crate::wide(&format!("/select,\"{}\"", path.display()));
                unsafe {
                    ShellExecuteW(
                        std::ptr::null_mut(),
                        crate::wide("open").as_ptr(),
                        crate::wide("explorer.exe").as_ptr(),
                        args.as_ptr(),
                        std::ptr::null(),
                        SW_SHOWNORMAL,
                    );
                }
                crate::set(
                    w,
                    10,
                    &format!("Saved {name}. Send it with a GitHub issue so support can be added."),
                );
                return Ok(path);
            }
            Err(e) => last = format!("Cannot write {}: {e}", path.display()),
        }
    }
    Err(last)
}

fn build(date: &str) -> String {
    let mut out = format!(
        "Lazer support report\nLazer version: {}\nWindows: {}\nDate: {date}\n\n",
        env!("CARGO_PKG_VERSION"),
        windows_version()
    );
    match devices::scan() {
        Ok(models) => {
            out += "Razer models found:\n";
            if models.is_empty() {
                out += "  (none)\n";
            }
            for d in models {
                let known = TARGETS[..4]
                    .iter()
                    .any(|t| format!("1532:{:04x}", t.pid) == d.id);
                out += &format!(
                    "  {}  {}  {}\n",
                    d.id,
                    d.name,
                    if known {
                        "recognised"
                    } else {
                        "NOT recognised"
                    }
                );
            }
        }
        Err(e) => out += &format!("Razer models found: scan failed: {e}\n"),
    }
    out += "\n";
    match devices::report() {
        Ok(r) => out += &r,
        Err(e) => out += &format!("HID enumeration failed: {e}\n"),
    }
    out
}

fn windows_version() -> String {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("cmd")
        .args(["/c", "ver"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

/// ("2026-12-21 13:45:07 UTC", "20261221-134507") for seconds since 1970.
fn utc(secs: u64) -> (String, String) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (h, m, s) = (rem / 3600, rem / 60 % 60, rem % 60);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    (
        format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02} UTC"),
        format!("{y:04}{mo:02}{d:02}-{h:02}{m:02}{s:02}"),
    )
}

#[cfg(test)]
mod tests {
    use super::utc;

    #[test]
    fn formats_utc_dates() {
        assert_eq!(utc(0).1, "19700101-000000");
        assert_eq!(utc(1_798_292_707).0, "2026-12-26 13:45:07 UTC");
        assert_eq!(utc(951_782_400).1, "20000229-000000");
    }

    #[test]
    #[ignore = "enumerates real HID devices"]
    fn real_report() {
        println!("{}", super::build("test"));
    }
}
