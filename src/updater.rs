//! In-app updates, only when Settings > "Check for updates" is pressed.
//! Lazer never goes online by itself. The network work runs on a background
//! thread; results come back to the window as `MSG` and are applied by
//! [`done`] on the UI thread.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP, WM_CLOSE};

/// Posted to the main window when a check or install finishes.
pub const MSG: u32 = WM_APP + 7;
const LATEST: &str = "https://api.github.com/repos/dudedagger42/lazer/releases/latest";
const AGENT: &str = "Lazer-updater";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub exe: String,
    pub sha: String,
}
enum State {
    Idle,
    Busy,
    Available(Release),
}
static STATE: Mutex<State> = Mutex::new(State::Idle);
/// What the background thread produced, taken by [`done`].
enum Outcome {
    UpToDate(String),
    Available(Release),
    Installed,
    Failed(String),
}
static OUTCOME: Mutex<Option<Outcome>> = Mutex::new(None);

/// Set while the startup check runs: only a newer version is reported.
static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// At startup: looks for a newer release in the background. Says nothing
/// unless one exists, and never installs by itself.
pub fn check_on_start(w: HWND) {
    if std::env::var_os("LAZER_NO_UPDATE_CHECK").is_some() {
        return;
    }
    let mut state = STATE.lock().unwrap();
    if matches!(*state, State::Idle) {
        *state = State::Busy;
        QUIET.store(true, std::sync::atomic::Ordering::Relaxed);
        let hwnd = w as usize;
        std::thread::spawn(move || finish(hwnd, check()));
    }
}
/// The Updates button. Returns the status line to show now.
pub fn click(w: HWND) -> &'static str {
    let mut state = STATE.lock().unwrap();
    let hwnd = w as usize;
    match std::mem::replace(&mut *state, State::Busy) {
        State::Busy => "Still working on the update...",
        State::Idle => {
            std::thread::spawn(move || finish(hwnd, check()));
            "Checking for updates..."
        }
        State::Available(release) => {
            std::thread::spawn(move || finish(hwnd, install(&release)));
            "Downloading the update..."
        }
    }
}
fn finish(hwnd: usize, outcome: Outcome) {
    *OUTCOME.lock().unwrap() = Some(outcome);
    unsafe {
        PostMessageW(hwnd as HWND, MSG, 0, 0);
    }
}
/// Handles `MSG` on the UI thread: status line (control 10) and button text.
pub fn done(w: HWND, button: i32) {
    let Some(outcome) = OUTCOME.lock().unwrap().take() else {
        return;
    };
    let mut state = STATE.lock().unwrap();
    let quiet = QUIET.swap(false, std::sync::atomic::Ordering::Relaxed);
    match outcome {
        Outcome::UpToDate(_) | Outcome::Failed(_) if quiet => *state = State::Idle,
        Outcome::Available(r) if quiet => {
            crate::set(
                w,
                10,
                &format!(
                    "Lazer {} is available. Open Settings (gear) and click Install update.",
                    r.version
                ),
            );
            crate::set(w, button, "Install update");
            *state = State::Available(r);
        }
        Outcome::UpToDate(v) => {
            *state = State::Idle;
            crate::set(w, 10, &format!("Lazer {v} is up to date."));
        }
        Outcome::Available(r) => {
            crate::set(
                w,
                10,
                &format!("Lazer {} is available. Click Install update.", r.version),
            );
            crate::set(w, button, "Install update");
            *state = State::Available(r);
        }
        Outcome::Installed => {
            crate::set(w, 10, "Update installed. Restarting Lazer...");
            unsafe {
                PostMessageW(w, WM_CLOSE, 0, 0);
            }
        }
        Outcome::Failed(e) => {
            *state = State::Idle;
            crate::set(w, 10, &format!("Update failed: {e}"));
            crate::set(w, button, "Check for updates");
        }
    }
}

fn check() -> Outcome {
    let run = || -> Result<Outcome, String> {
        let body = get(LATEST)?;
        let release = parse(&body)?;
        let current = env!("CARGO_PKG_VERSION");
        Ok(if newer(&release.version, current)? {
            Outcome::Available(release)
        } else {
            Outcome::UpToDate(current.into())
        })
    };
    run().unwrap_or_else(Outcome::Failed)
}
fn install(release: &Release) -> Outcome {
    let run = || -> Result<(), String> {
        let exe = get(&release.exe)?;
        let sha = String::from_utf8_lossy(&get(&release.sha)?).into_owned();
        let want = sha
            .split_whitespace()
            .next()
            .ok_or("the .sha256 file is empty")?
            .to_ascii_lowercase();
        if hex(&sha256(&exe)) != want {
            return Err("the download did not match its SHA-256.".into());
        }
        let current = std::env::current_exe().map_err(|e| e.to_string())?;
        swap(&current, &exe)
    };
    match run() {
        Ok(()) => Outcome::Installed,
        Err(e) => Outcome::Failed(e),
    }
}
/// Lazer is a few MB; anything far bigger is not a Lazer release.
const MAX_DOWNLOAD: usize = 64 << 20;
fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}
/// The new exe to start once this instance has fully shut down.
static RELAUNCH: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
/// Puts `bytes` at `exe` (the running program) and keeps the old one as
/// `<exe>.old`. The update is fully written to `<exe>.new` first, so a crash
/// or kill at any point leaves a complete exe at the original path or
/// beside it. Restores the original on failure.
fn swap(exe: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let old = old_path(exe);
    let mut s = exe.as_os_str().to_owned();
    s.push(".new");
    let new = PathBuf::from(s);
    let written = std::fs::File::create(&new).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    if let Err(e) = written {
        let _ = std::fs::remove_file(&new);
        return Err(format!("could not write the update: {e}"));
    }
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(&new);
        return Err(format!("could not move Lazer aside: {e}"));
    }
    if let Err(e) = std::fs::rename(&new, exe) {
        let _ = std::fs::rename(&old, exe);
        let _ = std::fs::remove_file(&new);
        return Err(format!("could not put the update in place: {e}"));
    }
    *RELAUNCH.lock().unwrap() = Some(exe.to_path_buf());
    Ok(())
}
/// Called last in WM_DESTROY, after the session is saved and devices are
/// released, so the new instance never overlaps this one.
pub fn relaunch() {
    if let Some(exe) = RELAUNCH.lock().unwrap().take() {
        let _ = std::process::Command::new(exe).spawn();
    }
}
/// At startup: removes the `<exe>.old` a previous update left behind.
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
}

/// Reads tag_name and the lazer.exe / lazer.exe.sha256 asset URLs.
pub fn parse(json: &[u8]) -> Result<Release, String> {
    let v: serde_json::Value =
        serde_json::from_slice(json).map_err(|e| format!("bad release data: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or("the release has no tag.")?;
    let asset = |name: &str| {
        v["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| a["name"] == name)
            .and_then(|a| a["browser_download_url"].as_str())
            .map(String::from)
            .ok_or(format!("the release has no {name}."))
    };
    Ok(Release {
        version: tag.trim_start_matches(['v', 'V']).into(),
        exe: asset("lazer.exe")?,
        sha: asset("lazer.exe.sha256")?,
    })
}
fn numbers(v: &str) -> Result<Vec<u64>, String> {
    v.trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("")
        .split('.')
        .map(|n| n.parse().map_err(|_| format!("bad version \"{v}\".")))
        .collect()
}
/// True when `latest` is a higher version than `current` (numeric parts).
pub fn newer(latest: &str, current: &str) -> Result<bool, String> {
    let (mut a, mut b) = (numbers(latest)?, numbers(current)?);
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    Ok(a > b)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// HTTPS GET with WinHTTP (follows redirects). Errors on non-200.
fn get(url: &str) -> Result<Vec<u8>, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or("only https downloads are allowed.")?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let path = if path.is_empty() { "/" } else { path };
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }
    let fail = |what: &str| {
        format!(
            "{what} failed (error {}). Check the internet connection.",
            std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
        )
    };
    unsafe {
        let session = Handle(WinHttpOpen(
            wide(AGENT).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        ));
        if session.0.is_null() {
            return Err(fail("Opening the connection"));
        }
        let connect = Handle(WinHttpConnect(
            session.0,
            wide(host).as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if connect.0.is_null() {
            return Err(fail("Connecting"));
        }
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err(fail("The request"));
        }
        let headers = wide("Accept: application/vnd.github+json, application/octet-stream\r\n");
        if WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            std::ptr::null(),
            0,
            0,
            0,
        ) == 0
            || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0
        {
            return Err(fail("Downloading"));
        }
        let mut status = 0u32;
        let mut size = 4u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            std::ptr::null_mut(),
        );
        if status != 200 {
            return Err(format!("the server answered {status}."));
        }
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            if WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            ) == 0
            {
                return Err(fail("Reading the download"));
            }
            if read == 0 {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > MAX_DOWNLOAD {
                return Err("the download is larger than expected.".into());
            }
        }
        Ok(body)
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
/// SHA-256 (FIPS 180-4).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256_vectors() {
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }
    #[test]
    fn version_compare() {
        assert!(newer("v0.9.3", "0.9.2").unwrap());
        assert!(newer("v0.10.0", "0.9.2").unwrap());
        assert!(newer("1.0", "0.9.9").unwrap());
        assert!(!newer("v0.9.2", "0.9.2").unwrap());
        assert!(!newer("0.9.2.0", "0.9.2").unwrap());
        assert!(!newer("v0.9.1", "0.9.2").unwrap());
        assert!(!newer("v0.8.10", "0.9.2").unwrap());
        assert!(newer("x", "0.9.2").is_err());
    }
    #[test]
    fn release_json() {
        let json = br#"{"tag_name":"v0.9.3","name":"Lazer 0.9.3","assets":[
            {"name":"lazer.exe.sha256","browser_download_url":"https://github.com/dudedagger42/lazer/releases/download/v0.9.3/lazer.exe.sha256"},
            {"name":"lazer.exe","browser_download_url":"https://github.com/dudedagger42/lazer/releases/download/v0.9.3/lazer.exe"}]}"#;
        assert_eq!(
            parse(json).unwrap(),
            Release {
                version: "0.9.3".into(),
                exe: "https://github.com/dudedagger42/lazer/releases/download/v0.9.3/lazer.exe"
                    .into(),
                sha: "https://github.com/dudedagger42/lazer/releases/download/v0.9.3/lazer.exe.sha256"
                    .into(),
            }
        );
        assert!(parse(br#"{"tag_name":"v1","assets":[]}"#).is_err());
        assert!(parse(b"not json").is_err());
    }
    #[test]
    fn swap_restores_on_failure() {
        let dir = std::env::temp_dir().join(format!("lazer-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("missing.exe");
        assert!(swap(&exe, b"new").is_err());
        assert!(!old_path(&exe).exists());
        assert!(!dir.join("missing.exe.new").exists());
        // A successful swap: new bytes in place, old kept, nothing half-written left.
        let exe = dir.join("lazer.exe");
        std::fs::write(&exe, b"old").unwrap();
        swap(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old");
        assert!(!dir.join("lazer.exe.new").exists());
        RELAUNCH.lock().unwrap().take();
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    #[ignore = "goes online"]
    fn real_latest_release() {
        let r = parse(&get(LATEST).unwrap()).unwrap();
        assert!(r.exe.ends_with("/lazer.exe"));
    }
}
