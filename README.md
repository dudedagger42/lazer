# Lazer

A small, independent Windows desktop utility for Razer peripherals, written in Rust. Native Win32 controls and GDI keep the app self-contained. No account, background service, telemetry, or web runtime.

**0.9.1 preview** opens on Devices. Pick a card for device settings. Cooling, battery and display open from the Blade card's Power button.

## Layout

- `lazer-core/` is **Lazer Core**, the compatibility layer: device discovery, HID transport and per-device protocols, with no UI. It is vendored here and built with the app by default.
- `src/` is the **Lazer Engine**, the app: the window, pages, lighting studio, effects and profiles. It talks to hardware only through Lazer Core.

## Lighting studio

- **Base** edits an individual device profile or a shared color arrangement through All supported.
- **Advanced** opens a shared canvas for the Blade, Huntsman, Basilisk and Firefly. Add an effect at bottom left, then drag across keys or LEDs. The device list selects whole devices and Quick selections offers groups. Use Ctrl to combine selections. Use the wheel over the canvas to zoom at the pointer, or use + and -. Right-drag to pan. Maximize the window or press F11 for fullscreen. Esc restores the prior layout.
- Select an existing layer to highlight its assigned LEDs, including after Load. New selections add LEDs to the layer. Clear selected removes the selected LEDs from it. Reorder, hide or delete layers using the controls underneath. The top visible assignment wins. Up to eight layers are supported.
- Use the right panel for colors and speed. Wave also has width and angle. White on Wave and Wheel selects the rainbow palette. Cycle follows its own palette. Pause freezes the preview.
- Save stores the layers locally. Legacy three-zone scenes load as a Static layer. Run effect streams lighting while Advanced is open. Still and Apply frame send only one frame. Each device skips frames independently when busy. Unconfirmed means the hardware did not acknowledge a frame. A failed device stops independently. Stop or leave Advanced to end playback. The devices retain the last frame. No lighting output starts on load.
- For scenes created in 0.9, select the Wave layer and click the keyboard name to include any missing matrix positions. Device layouts are approximate. LED addresses, key alignment and live animation speed still need physical verification. Close competing RGB controllers before testing.

## Power

Available on the Blade 16 RZ09-0483 with HID product 029f. Opening Power or clicking Refresh reads the two fan tachometers, firmware control modes, charge ceiling, and Windows battery and AC state. These are snapshots. Selecting a preset makes no hardware change.

- **Performance**  Silent, Balanced and Boost switch the Blade's firmware performance mode, like Synapse. Boost is firmware Custom with CPU Boost and GPU High and needs AC. Select a mode, then Apply mode. Lazer reads the mode back after writing and reports if the Blade did not take it. Leaving Boost turns Max fan off first; a manual or timed fan setting must be set to Auto first. Mode values come from public notes for this model (Balanced 0, Custom 4, Silent 5). Reading Custom with CPU Boost and GPU High was confirmed on the test Blade; switching to Silent and Balanced still needs a hardware check.
- **Display**  Select a supported rate to start a live 15-second preview on the internal panel. Choose Keep for this Windows session or Revert. **Automatic refresh rate** is on by default: while Lazer runs it sets 60 Hz on battery and the panel's highest listed rate on AC, at launch and on every power change, and reads the mode back to confirm. Exiting leaves the current rate. Turn Automatic off to keep a rate of your choice. Set the environment variable `LAZER_NO_DISPLAY_AUTO` to start with it off (the test scripts do).
- **Cooling**  Choose Auto to return both fans to firmware control. The optional AC-only boost requests 5000 RPM for five minutes while retaining the current performance profile. It declines to start if either fan already reports at least 5000 RPM, a manual mode is active, or the readings are unstable. Apply fans checks the controller setpoints. Measured speeds can differ from a requested target.
- **Max fan** uses the Blade firmware override on AC with firmware Custom mode and automatic fans. The Windows Custom CPU preset is independent. Choose Max fan then Apply fans. Auto with Apply fans clears the override. Lazer attempts to release overrides it enabled on unplug, suspend and normal exit. A pre-existing Max setting remains untouched unless explicitly changed.
- **Battery**  Turn on the optimizer and use the slider or dropdown to select a limit from 50% to 80% in 5% steps, or turn the optimizer off, then click Apply limit. This changes the controller's charge ceiling and may persist across restarts. Off disables the cap. The app checks the setting for up to three seconds and skips unchanged settings.

The app attempts to restore Auto on timeout, loss of AC, suspend, or normal exit. If the app is killed or the controller stops responding, automatic restoration is not guaranteed. Reopen Power and check both fans. Choose Auto and Apply fans if needed. Avoid running multiple fan controllers at the same time. Controller reads sometimes failed with Synapse services running. If the Blade does not confirm, close competing controllers and refresh.

Experimental status: live readings tested on RZ09-0483. Changes to hardware power settings have only been exercised with a simulated controller. Run `cargo test live_snapshot -- --ignored --nocapture` for a read-only check. See [first test](FIRST_TEST.md).

## Device dashboard
Select the Basilisk in Devices for sensitivity or use **Mouse DPI** from its Base lighting page. Apply DPI changes both axes immediately and checks the result with a second read.

| Device | USB product ID | Groups 1 / 2 / 3 | Status |
|---|---|---|---|
| Basilisk V3 Pro HyperSpeed | 00ab | Wheel / logo / underglow | DPI and lighting tested on a physical mouse |
| Huntsman Elite | 0226 | Keys / edge / wrist rest | Solid red confirmed with Chroma SDK services paused, zone layout experimental |
| Firefly | 0c00 | Three consecutive five-LED sections | Solid red confirmed with Chroma SDK services paused, zone layout experimental |
| Blade | 029f | Left / center / right keyboard columns | Solid color and idle fade workaround confirmed |

**All supported** and **Blade** start in **One color** mode. One color sends the same RGB values to every zone. Choose **Zones** for three independent colors. Older multi-color profiles reopen in Zones. Saving in One color replaces the profile's other two colors, so use a new name to keep both versions.

The Blade 16 (RZ09-0483, PID 029f) uses six standard keyboard rows and one activation command. Its firmware acknowledged the earlier extended static red command without visible lighting. Solid colors request the native static effect on the Huntsman and Firefly. An explicit rejection triggers one attempt using a custom frame. The Basilisk uses its custom frame. Select Blade to test the laptop alone. In Blade or All supported > One color, Test red changes the draft to Exact at 100% and immediately applies #FF0000 without saving.

The status line identifies the color and device responses. Accepted means a successful matching command response. Frame accepted indicates the fallback. Unconfirmed means at least one expected response was missing. Rejected indicates a firmware refusal and failed indicates a communication or identification error. No response verifies the visible color or duration of the effect.

Shared lighting does not edit individual profiles. If more than one unit of a model is present, disconnect duplicates before applying.

A hardware test is still needed for the additional lighting layouts. Public references disagree on the Huntsman row count. This preview uses six key rows, two edge rows and one wrist-rest row as a working assumption. The Blade layout assumes 16 columns. The device illustrations are schematic.

### Blade idle fade

Applying non-black lighting to the Blade directly or through All supported starts **Keep Blade lit**. Leave Lazer open or minimized. While unlocked with the display on, Lazer reads keyboard brightness every three seconds to prevent firmware idle fade. This uses a cached HID handle, with no repeated color changes, disk logging, power policy edits or driver-mode changes. Keeping LEDs lit can increase battery use.

The toggle appears under Blade and All supported. Turning it off prevents automatic activation for this session. Applying black stops the timer. Closing Lazer stops it too. A failed read turns it off and reports the error. Click the toggle to retry.

Run `tests/dashboard.ps1 -BladeIdle` with the Blade connected to check the timer beyond one minute and simulate lock/unlock. Also check the visible keys using the [manual checklist](FIRST_TEST.md).

### Lighting

New presets start in Vivid at 100%. Vivid raises the strongest nonzero channel to full intensity and squares the relative levels of the other channels before brightness scaling. This can change hues and make dark colors bright. Black stays off. Exact at 100% sends the original RGB bytes. Older profiles use Exact and retain their saved brightness until edited and saved again.

Select a color field and type a hex color or choose a swatch. Copy to all uses the last selected color. Brightness scales the RGB values for all three groups. The eleven perimeter LEDs share the underglow color.

Save profile stores the preset locally under the selected device. The same name can be used across devices. Unsaved drafts survive switching devices until the window closes. Pre-0.5 profiles belong to the Basilisk. Loading or saving never applies settings to hardware. Old single-color profiles initially use that color for every zone. Use the latest build to edit profiles because older releases discard additional colors when saving.

**Apply lighting** is experimental. It checks the mouse with a DPI read or other peripherals with a firmware read, then sends the selected effect. Check the colors visually. A successful transfer does not verify LED output. Other lighting applications may replace the result. No background streaming runs. No automatic restore on exit.

The [transparent top-down PNG](assets/basilisk-top.png) is original schematic art generated by the same Rust renderer as the preview. Regenerate with `cargo test export_mouse -- --ignored`.

See [first test](FIRST_TEST.md) and [the roadmap](ROADMAP.md).

## Run

On Windows with the Rust MSVC toolchain and Visual Studio C++ Build Tools, run:

```powershell
cargo run --locked --release
```

The standalone executable is `target/release/lazer.exe`. The dashboard refreshes on Windows device changes and resume. A half-second delay groups bursts of notifications without idle polling. Use Rescan for a manual refresh.

## Profiles

Profiles live in `%LOCALAPPDATA%\Lazer\profiles.json`. Back up the file before editing it externally. Save under a different name to keep a copy.

## Contribute

Run `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. Use independent implementations and publicly documented interfaces.

Lazer is an independent project unaffiliated with Razer. All product names belong to their respective owners. MIT licensed.
## Protocol references

- [Basilisk V3 Pro device metadata and LED order](https://github.com/justinthevoid/uncoil/blob/main/devices/razer-basilisk-v3-pro.toml)
- [Extended RGB frame format](https://github.com/hyperb1iss/hypercolor/blob/main/docs/specs/17-razer-protocol-driver.md)
- [Basilisk receiver framing notes](https://github.com/kev-landry/basilisk-configurator/blob/main/docs/protocol.md)

- [Huntsman Elite matrix discussion](https://github.com/openrazer/openrazer/issues/1133)
- [Device IDs and matrix dimensions](https://hyperb1iss.github.io/uchroma/reference/razer-device-database.html)

Run `cargo test live_probe -- --ignored --nocapture` with the Huntsman, Firefly and Blade connected to check read-only firmware communication. The Windows dashboard test in tests/dashboard.ps1 exercises profiles in an isolated temporary folder and sends no lighting commands.

- [Keyboard static effect format](https://github.com/hex-dump/perihub/blob/main/docs/protocols/razer-keyboards.md)

- [Lighting effect IDs](https://hyperb1iss.github.io/uchroma/reference/razer-protocol-reference.html)

- [Blade 16 standard keyboard frame documentation](https://github.com/TimandXiyu/razerblade-cli/blob/main/README.md) describes a different model year. Treat support on the 2023 model as experimental.

- [Blade 16 2023 idle fade and brightness-read workaround](https://github.com/sqmagellan/razer-ctl)


## Power references

- [Model-specific fan and battery notes for the 2023 Blade 16](https://github.com/sqmagellan/razer-ctl)
- [Public HID command table for a related Blade 16](https://github.com/TimandXiyu/razerblade-cli/blob/main/README.md)
- [Razer Blade battery guidance](https://mysupport.razer.com/app/answers/detail/a_id/4565)

The controller on the test 0483 returned 0xBC for charge-limit read 07/92 (enabled, 60%) and 0x02 for 07/8F. Lazer reads the cap from 07/92. No code from other utilities is bundled.
