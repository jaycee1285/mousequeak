//! Dedicated device-I/O thread (PLAN §7). The UI thread sends `Cmd`, receives
//! `Update`, and never blocks on hidraw. The worker (re)connects lazily so a
//! replug + refresh recovers without restarting.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};

use crate::hid::{Device, DeviceInfo, Hid, find_all_config};
use crate::proto::block::Settings;
use crate::proto::buttons::ButtonInfo;
use crate::proto::sensor::SensorFields;
use crate::proto::{self, Variant, g305};
use crate::remap::{self, Binding, Remapper};

#[derive(Debug, Clone)]
pub enum Cmd {
    ReadAll,
    ReadButtons,
    SetDpi { index: usize, value: u16 },
    SetActiveDpi(usize),
    SetRate { hz: u32 },
    SetSensor(SensorFields),
    SetAngle { degrees: u8, enable: bool },
    SetDebounce(u8),
    SetSleep(u8),
    SetButtonMouse { id: u8, action: String },
    SetButtonMedia { id: u8, action: String },
    SetButtonDisable(u8),
    SetButtonDefault(u8),
    SetMacro { id: u8, events: Vec<u8> },
    SetProfile(u8),
    FactoryReset,
    CheckUpdate,
    Shutdown,
}

pub enum Update {
    Remap(remap::State),
    Connected { name: String, variant: Variant, firmware: String, transport: &'static str },
    Settings(Box<Settings>),
    Buttons(Vec<ButtonInfo>),
    /// Result of a write, after read-back. Drives the ✓/✗ status line.
    Written { ok: bool, msg: String },
    /// Non-fatal status from an incomplete porting slice.
    Notice(String),
    /// Opt-in firmware check result; None = lookup failed/offline.
    Firmware { latest: Option<String> },
    Error(String),
}

pub struct Worker {
    pub cmd_tx: Sender<Cmd>,
    pub update_rx: Receiver<Update>,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn spawn() -> Worker {
        let (cmd_tx, cmd_rx) = channel::<Cmd>();
        let (update_tx, update_rx) = channel::<Update>();
        let handle = thread::spawn(move || run(cmd_rx, update_tx));
        Worker {
            cmd_tx,
            update_rx,
            handle: Some(handle),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(Cmd::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run(cmd_rx: Receiver<Cmd>, update_tx: Sender<Update>) {
    let mut dev: Option<Device> = None;
    let remapper = Remapper::spawn(update_tx.clone());
    while let Ok(cmd) = cmd_rx.recv() {
        if matches!(cmd, Cmd::Shutdown) {
            break;
        }
        // Host mappings do not require a working HID++ connection.
        let host_binding = match &cmd {
            Cmd::SetButtonMouse { id, action } if remap::host_index(*id).is_some() =>
                Some((*id, Binding::mouse(action))),
            Cmd::SetButtonMedia { id, action } if remap::host_index(*id).is_some() =>
                Some((*id, Binding::media(action))),
            Cmd::SetButtonDisable(id) if remap::host_index(*id).is_some() =>
                Some((*id, Ok(Binding::Disable))),
            Cmd::SetButtonDefault(id) if remap::host_index(*id).is_some() =>
                Some((*id, Ok(Binding::Default))),
            _ => None,
        };
        if let Some((id, binding)) = host_binding {
            match binding {
                Ok(binding) => remapper.set(id, binding),
                Err(e) => { let _ = send(&update_tx, Update::Notice(e.to_string())); }
            }
            continue;
        }
        if matches!(cmd, Cmd::ReadButtons) { remapper.refresh(); }
        // Ensure connected before any device command.
        if dev.is_none() {
            match ensure_connected(&update_tx) {
                Ok((d, vid, pid)) => {
                    dev = Some(d);
                    let _ = (vid, pid);
                }
                Err(stop) => {
                    if stop {
                        break;
                    }
                    continue;
                }
            }
        }
        let stop = match cmd {
            Cmd::Shutdown => true,
            // Firmware lookup is disabled until Mouse's G305 firmware feature
            // replaces the copied Keychron updater.
            Cmd::CheckUpdate => {
                let _ = send(
                    &update_tx,
                    Update::Notice("G305 firmware check is not ported yet".into()),
                );
                false
            }
            other => {
                let mut updates = handle(other.clone(), dev.as_mut().unwrap());
                // Stale fd / transport hiccup (e.g. node re-enumerated): drop,
                // reconnect, and retry once before surfacing any error — so the
                // user doesn't have to refresh twice.
                if updates.iter().any(|u| matches!(u, Update::Error(_))) {
                    dev = None;
                    if let Ok((d, vid, pid)) = ensure_connected(&update_tx) {
                        dev = Some(d);
                        let _ = (vid, pid);
                        updates = handle(other, dev.as_mut().unwrap());
                    }
                }
                let mut closed = false;
                let mut drop_dev = false;
                for u in updates {
                    drop_dev |= matches!(u, Update::Error(_));
                    if send(&update_tx, u) {
                        closed = true;
                        break;
                    }
                }
                if drop_dev {
                    dev = None; // drop; reconnect on next command
                }
                closed
            }
        };
        if stop {
            break;
        }
    }
}

/// Execute one connected-device command, returning the Updates to emit in
/// order. An `Update::Error` in the result signals the caller to drop and
/// reconnect the device. `CheckUpdate`/`Shutdown` are handled by `run`.
fn handle(cmd: Cmd, dev: &mut dyn Hid) -> Vec<Update> {
    let _ = dev;
    match cmd {
        Cmd::ReadAll => match g305::read_model(dev) {
            Ok(model) => vec![Update::Settings(Box::new(model.settings))],
            Err(e) => vec![Update::Notice(format!("G305 settings read failed: {e}"))],
        },
        Cmd::ReadButtons => match g305::read_buttons(dev) {
            Ok(buttons) => vec![Update::Buttons(buttons)],
            Err(_) => vec![Update::Notice(
                "G305 button inventory unavailable; run live_read_buttons_inventory for details".into(),
            )],
        },
        Cmd::SetDpi { value, .. } => match g305::set_current_dpi(dev, value) {
            Ok(v) => {
                let mut out = vec![Update::Written {
                    ok: true,
                    msg: format!("DPI set to {v}"),
                }];
                match g305::read_model(dev) {
                    Ok(model) => out.push(Update::Settings(Box::new(model.settings))),
                    Err(e) => out.push(Update::Notice(format!("DPI set, refresh failed: {e}"))),
                }
                out
            }
            Err(e) => vec![Update::Written {
                ok: false,
                msg: e.to_string(),
            }],
        },
        Cmd::SetRate { .. } => vec![Update::Written {
            ok: false,
            msg: "polling writes are disabled; readback only".into(),
        }],
        Cmd::SetActiveDpi(_)
        | Cmd::SetSensor(_)
        | Cmd::SetAngle { .. }
        | Cmd::SetDebounce(_)
        | Cmd::SetSleep(_)
        | Cmd::SetButtonMouse { .. }
        | Cmd::SetButtonMedia { .. }
        | Cmd::SetButtonDisable(_)
        | Cmd::SetButtonDefault(_)
        | Cmd::SetMacro { .. }
        | Cmd::SetProfile(_)
        | Cmd::FactoryReset => vec![Update::Written {
            ok: false,
            msg: "writes are disabled until G305 feature handlers are ported".into(),
        }],
        Cmd::CheckUpdate | Cmd::Shutdown => vec![],
    }
}

fn send(tx: &Sender<Update>, u: Update) -> bool {
    tx.send(u).is_err()
}

/// Connect, announcing it. Returns the device + (vid, pid). Err(true) = channel
/// closed (stop); Err(false) = retry later.
fn ensure_connected(tx: &Sender<Update>) -> Result<(Device, u16, u16), bool> {
    match connect() {
        Ok((di, mut d)) => {
            let (vid, pid) = (di.vid, di.pid);
            let variant = proto::detect(di.usage_page);
            let name = if di.name.is_empty() {
                format!("Logitech G305 {vid:04x}:{pid:04x}")
            } else {
                dedupe_words(&di.name)
            };
            let transport = match pid {
                0xC539 | 0xC53A | 0xC53F => "2.4 GHz",
                0x4074 => "wired",
                _ => "wired",
            };
            let firmware = g305::read_firmware(&mut d).unwrap_or_else(|_| "HID++ probed".into());
            if send(tx, Update::Connected { name, variant, firmware, transport }) {
                return Err(true);
            }
            Ok((d, vid, pid))
        }
        Err(e) => Err(send(tx, Update::Error(e))),
    }
}

/// Collapse consecutive duplicate words (device HID_NAME repeats "Logitech G305").
fn dedupe_words(s: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for w in s.split_whitespace() {
        if out.last() != Some(&w) {
            out.push(w);
        }
    }
    out.join(" ")
}

fn connect() -> Result<(DeviceInfo, Device), String> {
    let candidates = find_all_config();
    if candidates.is_empty() {
        return Err("Logitech G305 HID++ device not found (VID 046d, PIDs c539/c53a/c53f/4074). \
                    Plug in the receiver, then check packaging/NIXOS-UDEV.md if hidraw is not readable."
            .to_string());
    }

    let mut last = String::new();
    for info in candidates {
        match Device::open(&info.node) {
            Ok(mut d) => match d.probe_hidpp_root() {
                Ok(()) => return Ok((info, d)),
                Err(e) => last = format!("{} opened but HID++ probe failed ({e})", info.node),
            },
            Err(e) => last = format!("cannot open {} ({e})", info.node),
        }
    }
    Err(format!(
        "no responding Logitech G305 HID++ node — {last}.\n\
         If this is a permissions error, load packaging/99-logitech-g305.rules via \
         NixOS `services.udev.extraRules`; see packaging/NIXOS-UDEV.md."
    ))
}

#[cfg(test)]
#[path = "worker_test.rs"]
mod tests;
