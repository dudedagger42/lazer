# First test: 0.2 preview (Windows)

- Connect the Basilisk V3 Pro wireless dongle (HID ID `1532:00ab`) and launch the preview.
- Unplug and reconnect the dongle. Confirm the dashboard updates automatically each time. With the dongle unplugged, verify that DPI controls cannot act on another model.
- Click **Read DPI**. Record the X and Y values shown in the status area. Check that the editor's DPI value stays unchanged.
- Enter a DPI value one step from your current value, for example `1650` if both axes read `1600`. Skip changes if X and Y differ, because the editor only supports equal axes. Click **Apply DPI**, cancel the confirmation, and read DPI again to confirm the original values.
- Apply the same editor value and confirm. Check that Lazer verifies the change by reading it back, then use **Read DPI** to confirm both axes match the editor value.
- Try `825` and `30050`. Confirm both values are rejected and both axes retain the last applied value. Valid values range from 100 to 30,000 in increments of 50.
- Power cycle the mouse and read DPI again. Check that the applied value was not saved to the mouse's onboard profile.
- Restore your original DPI if necessary. Confirm the color preview changes locally without affecting hardware lighting.
