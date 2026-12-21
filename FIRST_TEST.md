# First test: 0.4 preview (Windows)

DPI read and apply were exercised by the user on the previous release. This checklist covers the updated interface and confirms that apply still verifies its result.

- Connect the Basilisk V3 Pro wireless dongle (HID ID `1532:00ab`) and launch the preview.
- Confirm the Dashboard has **Read DPI** and **Apply DPI** controls and that the Performance and Lighting tabs open.
- Click **Read DPI** and record the X and Y values from the status area. Confirm the editor value stays unchanged.
- If the original axes match, set a nearby DPI value from 100 to 30,000 in steps of 50, then click **Apply DPI**. Confirm it applies directly and status reports successful readback. Click **Read DPI** to check both axes, then restore the original value.
- Check that DPI presets are available and can be used to set the editor value.
- Set the wheel to cyan, logo to pink and underglow to purple at 75%. Save as a new preset. Reload it and confirm the three colors return without hardware changes.
- With the wireless mouse awake and other RGB controllers closed, click Apply lighting. Check the colors visually and record which zones changed. If they differ from the preview, note the actual color for each group.
- Test Copy to all and confirm the preview matches. Apply a preferred color to finish. Closing the app does not restore an earlier effect.
- Confirm DPI read/apply target the supported dongle only; other listed devices remain inventory only.
