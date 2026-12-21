//! Lazer Core: the hardware compatibility layer. Device discovery, HID
//! transport and the per-device protocols live here, with no UI. The Lazer
//! Engine (the app) builds the front end and RGB effects on top of it.
//!
//! Every command here is written from public documentation and checked on
//! hardware where noted; no code from other projects is included.
pub mod basilisk;
pub mod devices;
pub mod peripheral;
