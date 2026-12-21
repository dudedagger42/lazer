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

## 1.0 · Windows release

- Package the app and document supported Windows versions and device capabilities.
- Verify install, upgrade, uninstall, and local profile migration on clean Windows systems.
