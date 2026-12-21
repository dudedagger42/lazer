# First test: 0.3 preview (Windows)

DPI read and apply were exercised by the user on the previous release. This checklist covers the updated interface and confirms that apply still verifies its result.

- Connect the Basilisk V3 Pro wireless dongle (HID ID `1532:00ab`) and launch the preview.
- Confirm the Dashboard has **Read DPI** and **Apply DPI** controls and that the Performance and Lighting tabs open.
- Click **Read DPI** and record the X and Y values from the status area. Confirm the editor value stays unchanged.
- If the original axes match, set a nearby DPI value from 100 to 30,000 in steps of 50, then click **Apply DPI**. Confirm it applies directly and status reports successful readback. Click **Read DPI** to check both axes, then restore the original value.
- Check that DPI presets are available and can be used to set the editor value.
- Change lighting settings and confirm they are local previews/settings only and do not control device RGB.
- Confirm DPI read/apply target the supported dongle only; other listed devices remain inventory only.
