//! mousequeak-core: Logitech G305 mouse HID protocol, transport, and device worker.
//! Frontend-agnostic — shared by the TUI and the desktop app.

pub mod hid;
pub mod proto;
pub mod remap;
pub mod update;
pub mod watch;
pub mod worker;
