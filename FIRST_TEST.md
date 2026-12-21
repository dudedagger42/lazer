# First test: 0.5.4 preview (Windows)

DPI read and apply were exercised by the user on the previous release. This checklist covers the updated interface and confirms that apply still verifies its result.

- Connect the Basilisk V3 Pro wireless dongle (HID ID `1532:00ab`) and launch the preview.
- Confirm the Dashboard has **Read DPI** and **Apply DPI** controls and that the Mouse DPI and Lighting tabs open.
- Click **Read DPI** and record the X and Y values from the status area. Confirm the editor value stays unchanged.
- If the original axes match, set a nearby DPI value from 100 to 30,000 in steps of 50, then click **Apply DPI**. Confirm it applies directly and status reports successful readback. Click **Read DPI** to check both axes, then restore the original value.
- Check that DPI presets are available and can be used to set the editor value.
- Set the wheel to cyan, logo to pink and underglow to purple at 75%. Save as a new preset. Reload it and confirm the three colors return without hardware changes.
- With the wireless mouse awake and other RGB controllers closed, click Apply lighting. Check the colors visually and record which zones changed. If they differ from the preview, note the actual color for each group.
- Test Copy to all and confirm the preview matches. Apply a preferred color to finish. Closing the app does not restore an earlier effect.
- Confirm read and apply for DPI are available for the supported Basilisk dongle only.

## Additional static lighting targets

- Connect the Huntsman keyboard (`1532:0226`), Firefly mouse mat (`1532:0c00`), or Blade laptop keyboard (`1532:029f`). Check that the device picker and illustration reflect the selected model.
- Save distinct colors under the same profile name for two targets. Switch between targets and reload the saved profiles. Confirm each target retains its own colors and legacy profiles remain available under Basilisk.
- With other RGB controllers closed, choose three distinct colors and apply lighting to one selected device. Check the Huntsman keys, edge, and wrist rest, the three Firefly strip sections, or the Blade keyboard's left, center, and right groups. Verify the other devices retain their previous lighting. Record the model ID, status, and visible colors.
- Select **All supported** and choose **Zones** to apply three shared colors with multiple supported devices present. Record which devices changed and any errors or skipped devices. Repeat with one supported device disconnected and check the result for the devices still present.


## Blade-only verification

Select Blade in My Devices, choose One color, and click Test red. The status line should name only the Blade. Note the status, whether all key rows illuminate, and whether the red persists for 90 seconds without typing. The test changes the draft without saving it. No profiles or power settings are written.

## One color and Blade timeout

Select All supported, One color and click Test red. This changes the current draft and sends pure red immediately. Record the full status line and the visible color of each device. Check each device and note the Blade status. Wait 90 seconds without typing. If the laptop lighting turns off, check whether pressing a key wakes it. Repeat with #00FF00 and #0000FF to distinguish swapped channels from brightness differences.

Check that Keep Blade lit shows On after applying red. Minimize Lazer and leave the display on and the session unlocked for at least 90 seconds. Confirm that the keys remain red and Fn controls work. Toggle it off to allow normal idle fade.
