# Lazer roadmap

Lazer is a lightweight Windows desktop app for discovering Razer peripherals and managing local settings profiles. Development uses public interfaces and independently written code.

## 0.1 · Device inventory and local profiles

- List connected Razer HID models without exposing serial numbers or sending device commands. Identical models share one inventory row.
- Create, edit, and delete local profiles with DPI, brightness, and color. Retain saved profiles across app restarts.
- Check the Windows UI with a supported peripheral, with multiple devices connected, and with no Razer peripherals connected.

## 0.2 · Device support and detection

- Test representative mice, keyboards, and wireless receivers on Windows. Document limitations by model and connection type.
- Improve device names and evaluate per-device grouping where Windows exposes multiple HID interfaces for one peripheral.
- Evaluate device-change notifications and test hot-plugging, sleep, and resume.

## 0.3 · Applying profiles on supported devices

- Identify publicly documented device controls and record which models support each setting.
- Add explicit profile application for verified controls. Surface unsupported settings and failed writes in the UI.
- Validate writes on physical devices, including disconnects during application and settings verification wherever readback is available.

## 1.0 · Windows release

- Package the app and document supported Windows versions and device capabilities.
- Verify install, upgrade, uninstall, and local profile migration on clean Windows systems.
