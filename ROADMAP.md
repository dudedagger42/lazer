# Lazer roadmap

Lazer is a lightweight Windows desktop app for discovering Razer peripherals and managing local settings profiles. Development uses public interfaces and independently written code.

## 0.1 · Device inventory and local profiles

- List connected Razer HID models without exposing serial numbers or sending device commands. Identical models share one inventory row.
- Create, edit, and delete local profiles with DPI, brightness, and color. Retain saved profiles across app restarts.
- Check the Windows UI with a supported peripheral, with multiple devices connected, and with no Razer peripherals connected.

## 0.2 preview · DPI controls for Basilisk V3 Pro

- Support **Read DPI** and **Apply DPI** on the Dashboard for the Basilisk V3 Pro wireless dongle (`1532:00ab`) only.
- Show current X and Y DPI values in status text. Apply the editor value to both axes after confirmation and verify each change by reading it back. Accept 100 to 30,000 DPI in increments of 50. Changes are volatile.
- Refresh device inventory automatically when Windows reports a device change.
- Keep lighting controls local only; do not control device RGB.
- DPI read and apply were tested by the user in this release.

## 0.3 preview · Presets and tabs

- Add DPI presets and Performance and Lighting tabs.
- Keep lighting local only.
- Apply DPI directly from the Dashboard for the supported dongle and verify each write with a second read.

## 0.4 preview - Static lighting

- Save wheel, logo and grouped underglow colors with each profile.
- Preview on an original top-down illustration and send one custom frame on request.
- Verify zone ordering on physical hardware before extending independent strip controls.

## 0.5 preview - Peripheral lighting

- Add a device picker for the Basilisk V3 Pro wireless receiver, Huntsman keyboard (`0226`), Firefly mouse mat (`0c00`), and Blade laptop keyboard (`029f`). DPI remains specific to the Basilisk receiver.
- Save independent lighting profiles by target. Existing profiles load under Basilisk.
- Apply three experimental static lighting colors to the selected device. The preview groups Huntsman lighting into keys, edge, and wrist rest, Firefly lighting into three strip sections, and Blade lighting into left, center, and right keyboard groups.
- Use **All supported** to send three shared colors to connected supported devices. Verify the effect visually and record results separately for each device.

## 0.6 experimental preview - Blade 16 power controls

- Add an experimental power preview for the Blade 16 (2023), model `RZ09-0483` (`1532:029f`).
- Provide fan **Auto** and timed cooling at 5000 RPM for five minutes. Timed cooling is available on AC power only.
- Provide a charge cap of Off or 50–80% in 5% steps.
- Keep fan and charge controls on separate cards with explicit **Apply** actions. Read and inspect displayed settings first; apply only when deliberately testing a change.

## 0.7 - Power pages

- Provide AC and battery CPU presets through the Windows power plan, with separate cooling controls.
- Show the active charge cap, switch and slider. Preview panel refresh rates with a timed revert.

## 0.8 - Devices and lighting studio

- Open device settings from the hardware grid. Show and control firmware Max fan on the supported Blade.
- Preview, save and apply independent static colors for 12 zones across four devices.

## 0.9 - Advanced lighting workspace

- Select an effect, then assign keys or zones on the shared canvas. Restore highlights when revisiting a layer.
- Save and load layered scenes. Preview Static, Breath, Wave, Wheel, Cycle and Stars. Offer single-frame and opt-in live output.
- Verify physical key alignment and animation throughput on each device.

## Next - Macros and RGB effects

- Add a local macro editor with explicit key actions, delays, playback and an emergency stop.
- Extend scenes with brightness controls and additional effects.
- Keep edits in memory until Save and verify idle disk activity stays at zero.

## 1.0 · Windows release

- Package the app and document supported Windows versions and device capabilities.
- Verify install, upgrade, uninstall, and local profile migration on clean Windows systems.
