# Lazer

A small, independent Windows desktop utility for Razer peripherals, written in Rust. Native Win32 controls and GDI keep the app self-contained. No account, background service, telemetry, or web runtime.

**0.3 preview** adds DPI presets and Performance and Lighting tabs. DPI read and apply were tested by the user in the previous release. Apply DPI now runs without a confirmation popup and still verifies the result with a second read. DPI changes use volatile storage. Lighting controls are local only and do not change device lighting.

The Dashboard **Read DPI** and **Apply DPI** buttons target the Basilisk V3 Pro HyperSpeed receiver (`1532:00ab`) only. The device list is informational; other devices are inventory only.

See [first test](FIRST_TEST.md) and [the roadmap](ROADMAP.md).

## Run

On Windows with the Rust MSVC toolchain and Visual Studio C++ Build Tools, run:

```powershell
cargo run --locked --release
```

The standalone executable is `target/release/lazer.exe`. The dashboard refreshes on Windows device changes and resume. A half-second delay groups bursts of notifications without idle polling. Use Rescan for a manual refresh.

## Profiles

Profiles live in `%LOCALAPPDATA%\Lazer\profiles.json`. Back up the file before editing it externally. Saved presets are local; lighting is local only.

## Contribute

Run `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. Use independent implementations and publicly documented interfaces.

Lazer is an independent project unaffiliated with Razer. All product names belong to their respective owners. MIT licensed.