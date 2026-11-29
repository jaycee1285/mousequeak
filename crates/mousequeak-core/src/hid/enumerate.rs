//! Find Logitech G304/G305 HID++ candidates by scanning sysfs, pure-std
//! (no libudev). Mouse's Electron app filters node-hid devices to VID 046d,
//! known receiver/device PIDs, and the vendor HID++ interface.

use std::fs;

use crate::hid::device::{KNOWN_PIDS, VID};

pub const USAGE_PAGE_VENDOR: u16 = 0xFF00;

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub node: String,
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    pub usage_page: u16,
}

/// All known Logitech G304/G305 hidraw nodes, each with its collection's usage
/// page. The HID++ node is usually the vendor usage page 0xff00; if sysfs does
/// not expose that shape, callers still get the known PID candidates to report
/// a useful permissions/probe error.
pub fn enumerate() -> Vec<DeviceInfo> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hidraw") else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(node_name) = name.to_str() else { continue };
        let dev = format!("/sys/class/hidraw/{node_name}/device");

        let uevent = fs::read_to_string(format!("{dev}/uevent")).unwrap_or_default();
        let Some((vid, pid)) = parse_hid_id(&uevent) else { continue };
        if vid != VID || !KNOWN_PIDS.contains(&pid) {
            continue;
        }
        let hid_name = parse_hid_name(&uevent);
        let desc = fs::read(format!("{dev}/report_descriptor")).unwrap_or_default();
        let usage_page = first_usage_page(&desc).unwrap_or(0);

        let info = DeviceInfo {
            node: format!("/dev/{node_name}"),
            vid,
            pid,
            name: hid_name,
            usage_page,
        };
        out.push(info);
    }
    out.sort_by_key(|d| (d.usage_page != USAGE_PAGE_VENDOR, d.node.clone()));
    out
}

/// Preferred HID++ endpoint: known Logitech PID on vendor usage page 0xff00.
pub fn find_config() -> Option<DeviceInfo> {
    enumerate()
        .into_iter()
        .find(|d| d.usage_page == USAGE_PAGE_VENDOR)
}

/// All candidate G305 HID nodes. The caller probes each because sysfs usage
/// metadata differs by kernel/receiver mode.
pub fn find_all_config() -> Vec<DeviceInfo> {
    enumerate()
}

/// `HID_ID=0003:0000046D:0000C539` -> (vid, pid).
fn parse_hid_id(uevent: &str) -> Option<(u16, u16)> {
    let line = uevent.lines().find(|l| l.starts_with("HID_ID="))?;
    let value = line.trim_start_matches("HID_ID=");
    let mut parts = value.split(':');
    let _bus = parts.next()?;
    let vid = u32::from_str_radix(parts.next()?, 16).ok()? as u16;
    let pid = u32::from_str_radix(parts.next()?, 16).ok()? as u16;
    Some((vid, pid))
}

/// `HID_NAME=Logitech USB Receiver` -> the name (empty if absent).
fn parse_hid_name(uevent: &str) -> String {
    uevent
        .lines()
        .find(|l| l.starts_with("HID_NAME="))
        .map(|l| l.trim_start_matches("HID_NAME=").to_string())
        .unwrap_or_default()
}

/// First `06 LO HI` (Usage Page, 2-byte) item in a HID report descriptor.
fn first_usage_page(desc: &[u8]) -> Option<u16> {
    let mut i = 0;
    while i + 2 < desc.len() {
        if desc[i] == 0x06 {
            return Some(desc[i + 1] as u16 | ((desc[i + 2] as u16) << 8));
        }
        i += 1;
    }
    None
}

#[cfg(test)]
#[path = "enumerate_test.rs"]
mod tests;
