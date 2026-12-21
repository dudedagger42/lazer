# Lazer

A small, independent Windows desktop utility for Razer peripherals, written in Rust. Native Win32 controls and GDI keep the app self-contained. No account, background service, telemetry, or web runtime.

**0.2 preview** supports live DPI on the Basilisk V3 Pro HyperSpeed receiver (1532:00ab). The device list is informational. Both DPI buttons always target that receiver, regardless of selection. Other devices are inventory only. Color and brightness stay local.

- **Read DPI** shows both axes without changing the profile editor.
- **Apply DPI** asks before changing both axes to the editor value (100-30000 in steps of 50). The request uses volatile storage and checks the result with a second read. Record your original DPI first. Closing the app does not undo a change.
- **Save profile** only stores a local preset.

See [first test](FIRST_TEST.md). A physical read succeeded. Write behavior and persistence after power cycling still need physical testing.

## Run

On Windows with the Rust MSVC toolchain and Visual Studio C++ Build Tools, run:

```powershell
cargo run --locked --release
```

The standalone executable is target/release/lazer.exe. The dashboard refreshes on Windows device changes and resume. A half-second delay groups bursts of notifications without idle polling. Use Rescan for a manual refresh. The dashboard groups HID interfaces and identical units by product ID. A receiver may appear under its own name.

## Profiles

Choose a name, DPI (100–30000), brightness (0–100) and color (#RRGGBB). Save profile updates an exact, case-sensitive name. Change the name to save a copy. Select a list entry to edit or delete it. Use one running copy at a time to avoid conflicting changes.

Profiles live in %LOCALAPPDATA%\Lazer\profiles.json. Back up that file before editing it externally. If loading fails, the app reports the error and leaves the file alone.

## Contribute

Run cargo fmt --check, cargo test --locked and cargo clippy --locked --all-targets -- -D warnings. See [the roadmap](ROADMAP.md) for hardware milestones.

Use independent implementations and publicly documented interfaces. Record references, model IDs, transport and physical test results for proposed hardware support. Keep proprietary code, graphics, firmware and private device identifiers out of contributions.

Lazer is an independent project unaffiliated with Razer. All product names belong to their respective owners. MIT licensed.

## Disk activity

Lazer writes profile data only when you explicitly save a new or changed preset or confirm deletion of an existing one. Idle time, rescans, previews, and closing the app trigger no profile writes. Unsaved edits are discarded on exit. There is no periodic autosave or background logging.

On Windows, run `./tests/dashboard.ps1` after a release build to check idle process writes, simulated device and resume events, and profile saving in an isolated temporary directory. Pass `-Exe` with the executable path for a custom Cargo target directory.


## Hardware references

The independent Rust implementation uses the public [Basilisk protocol notes](https://github.com/kev-landry/basilisk-configurator/blob/main/docs/protocol.md) for report framing and [device metadata](https://github.com/justinthevoid/uncoil/blob/main/devices/razer-basilisk-v3-pro.toml) for receiver matching and DPI commands. Run `cargo test live_read -- --ignored --nocapture` for a read-only hardware check.
