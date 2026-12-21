# Device art

`assets/devices/` holds one photo-based image per device, made from the owner's own top-down photos:

- `<device>.png` is the unlit device on a transparent background.
- `<device>-light.png` is its light map. R is how much LED light shows at each pixel (legends, rings, edges). G is the LED lit there. B is soft glow around keys and under the device. A is the LED for that glow. LEDs are numbered from the device's first address (in `<device>.json`); 255 means none.

The app draws a frame by looking up each pixel's LED colour, with no image processing at runtime.

The scripts are the pipeline, in order: `cut.py` (background removal), `clean.py` (Blade skin removal, edge cleanup), `huntsman_body.py` (keyboard outline and redrawn dial), `fit.py`, `blade_keys.py` (key maps), `legends.py` (unlit keys and sharp legends), `small.py` (mouse and pad zones), `lightmap.py` (bake), and `render.py` (preview exactly as the app draws). They need `rembg`, `opencv-python-headless`, `numpy` and `pillow`. The raw photos are not in the repo.
