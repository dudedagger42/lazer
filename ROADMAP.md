# Lazer roadmap

Lazer is a lightweight Windows desktop app for discovering Razer peripherals and managing local settings profiles. Development uses public interfaces and independently written code.

## 0.1 · Device inventory and local profiles

- List connected Razer HID models without exposing serial numbers or sending device commands. Identical models share one inventory row.
- Create, edit, and delete local profiles with DPI, brightness, and color. Retain saved profiles across app restarts.
- Check the Windows UI with a supported peripheral, with multiple devices connected, and with no Razer peripherals connected.

## 0.2 preview - DPI controls for Basilisk V3 Pro

- Support **Read DPI** and **Apply DPI** on the Dashboard for the Basilisk V3 Pro wireless dongle (`1532:00ab`) only.
- Show the current X and Y DPI values in the status area. Apply the editor's DPI value to both axes after confirmation and verify the volatile change by reading it back. Accept 100 to 30,000 DPI in increments of 50.
- Refresh device inventory automatically when Windows reports a device change.
- Keep brightness and color as local profile fields. RGB control remains outside the preview scope.
- Run the [Windows hardware checklist](FIRST_TEST.md) before expanding device support.

## 0.3 · Applying profiles on supported devices

- Identify publicly documented device controls and record which models support each setting.
- Add explicit profile application for verified controls. Surface unsupported settings and failed writes in the UI.
- Validate writes on physical devices, including disconnects during application and settings verification wherever readback is available.

## 1.0 · Windows release

- Package the app and document supported Windows versions and device capabilities.
- Verify install, upgrade, uninstall, and local profile migration on clean Windows systems.
