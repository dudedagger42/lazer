# Lazer Core

The hardware compatibility layer for Lazer. It owns device discovery, the HID transport and every per-device protocol (Blade 16 lighting, fans, modes and charge limit; Basilisk V3 Pro lighting and DPI). It has no UI and no RGB effects: those live in the Lazer Engine, the app at the repo root.

Core is vendored into the Lazer repo as a workspace member and is built with the app by default.

## Rules for adding a device

- Write commands only from public documentation, or from your own capture of the hardware, never guessed.
- Read back after every write and report failure instead of assuming success.
- Gate power, fan and charge commands to models that have been checked on real hardware.
- No code is copied from GPL projects (for example neuron or OpenRazer). Facts such as command bytes and USB IDs may be used and reimplemented; note the source in a comment.
