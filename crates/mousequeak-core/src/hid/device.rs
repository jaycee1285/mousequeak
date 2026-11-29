//! Open a hidraw node and exchange Logitech HID++ 2.0 long reports.
//! This is ported from Mouse's `HidppProtocol`: report `0x11`, software id
//! `0x0f`, root feature lookup on feature index `0x00`.
#![allow(dead_code)]

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, poll};

use crate::hid::{Hid, HidError};

pub const VID: u16 = 0x046D;
pub const KNOWN_PIDS: &[u16] = &[0xC539, 0xC53A, 0xC53F, 0x4074];

const REPORT_LONG: u8 = 0x11;
const REPORT_SHORT: u8 = 0x10;
const REPORT_VERY_LONG: u8 = 0x12;
const LONG_LEN: usize = 20;
const SHORT_LEN: usize = 7;
const SOFTWARE_ID: u8 = 0x0F;
const ERROR_FEATURE_INDEX: u8 = 0x8F;

const WIRELESS_DEVICE_INDEX: u8 = 0x01;
const ROOT_FEATURE_INDEX: u8 = 0x00;
const ROOT_GET_FEATURE_FUNC: u8 = 0x00;

const TIMEOUT: Duration = Duration::from_millis(1000);

pub struct Device {
    file: File,
    feature_cache: HashMap<u16, u8>,
}

impl Device {
    pub fn open(path: &str) -> Result<Self, HidError> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| HidError::Open(path.to_string(), e))?;
        Ok(Device {
            file,
            feature_cache: HashMap::new(),
        })
    }

    pub fn get_feature_index(&mut self, feature_id: u16) -> Result<Option<u8>, HidError> {
        if let Some(&idx) = self.feature_cache.get(&feature_id) {
            return Ok(Some(idx));
        }
        let params = [(feature_id >> 8) as u8, feature_id as u8];
        let resp = self.send_hidpp(ROOT_FEATURE_INDEX, ROOT_GET_FEATURE_FUNC, &params)?;
        let Some(&idx) = resp.get(4) else {
            return Err(HidError::BadReply("feature lookup response too short".into()));
        };
        if idx == 0 && feature_id != 0 {
            Ok(None)
        } else {
            self.feature_cache.insert(feature_id, idx);
            Ok(Some(idx))
        }
    }

    pub fn probe_hidpp_root(&mut self) -> Result<(), HidError> {
        let _ = self.get_feature_index(0x0001)?;
        Ok(())
    }

    pub fn send_hidpp(&mut self, feature_index: u8, func_index: u8, params: &[u8]) -> Result<Vec<u8>, HidError> {
        let buf = Self::hidpp_long_frame(feature_index, func_index, params);
        let n = self.file.write(&buf)?;
        if n != buf.len() {
            return Err(HidError::ShortWrite(n, buf.len()));
        }
        self.read_hidpp_response(feature_index, func_index)
    }

    pub fn send_hidpp_short(&mut self, feature_index: u8, func_index: u8, params: &[u8]) -> Result<Vec<u8>, HidError> {
        let buf = Self::hidpp_short_frame(feature_index, func_index, params);
        let n = self.file.write(&buf)?;
        if n != buf.len() {
            return Err(HidError::ShortWrite(n, buf.len()));
        }
        self.read_hidpp_response(feature_index, func_index)
    }

    fn hidpp_long_frame(feature_index: u8, func_index: u8, params: &[u8]) -> Vec<u8> {
        let mut buf = vec![0u8; LONG_LEN];
        buf[0] = REPORT_LONG;
        buf[1] = WIRELESS_DEVICE_INDEX;
        buf[2] = feature_index;
        buf[3] = ((func_index & 0x0f) << 4) | SOFTWARE_ID;
        for (i, b) in params.iter().take(LONG_LEN - 4).enumerate() {
            buf[4 + i] = *b;
        }
        buf
    }

    fn hidpp_short_frame(feature_index: u8, func_index: u8, params: &[u8]) -> Vec<u8> {
        let mut buf = vec![0u8; SHORT_LEN];
        buf[0] = REPORT_SHORT;
        buf[1] = WIRELESS_DEVICE_INDEX;
        buf[2] = feature_index;
        buf[3] = ((func_index & 0x0f) << 4) | SOFTWARE_ID;
        for (i, b) in params.iter().take(SHORT_LEN - 4).enumerate() {
            buf[4 + i] = *b;
        }
        buf
    }

    fn read_hidpp_response(&mut self, feature_index: u8, func_index: u8) -> Result<Vec<u8>, HidError> {
        let mut rbuf = vec![0u8; 64];
        let start = Instant::now();
        while let Some(remaining) = TIMEOUT.checked_sub(start.elapsed()) {
            let remaining = remaining.as_millis().min(200) as i32;
            let mut fds = [PollFd::new(&self.file, PollFlags::IN)];
            let ready = poll(&mut fds, remaining).map_err(HidError::Poll)?;
            if ready == 0 {
                continue;
            }
            let n = self.file.read(&mut rbuf)?;
            if n < 4 || !matches!(rbuf[0], REPORT_LONG | REPORT_SHORT | REPORT_VERY_LONG) {
                continue;
            }

            if rbuf[2] == ERROR_FEATURE_INDEX {
                if n >= 6 && rbuf[3] == feature_index && ((rbuf[4] >> 4) & 0x0f) == func_index {
                    return Err(HidError::BadReply(format!("HID++ error 0x{:02x}", rbuf[5])));
                }
                continue;
            }

            let got_feature = rbuf[2];
            let got_func = (rbuf[3] >> 4) & 0x0f;
            if got_feature == feature_index && got_func == func_index {
                return Ok(rbuf[..n].to_vec());
            }
        }
        Err(HidError::Timeout(REPORT_LONG))
    }

}

impl Hid for Device {
    fn hidpp(&mut self, feature_id: u16, func_index: u8, params: &[u8]) -> Result<Option<Vec<u8>>, HidError> {
        let Some(feature_index) = self.get_feature_index(feature_id)? else {
            return Ok(None);
        };
        self.send_hidpp(feature_index, func_index, params).map(Some)
    }

    fn hidpp_short(&mut self, feature_id: u16, func_index: u8, params: &[u8]) -> Result<Option<Vec<u8>>, HidError> {
        let Some(feature_index) = self.get_feature_index(feature_id)? else {
            return Ok(None);
        };
        self.send_hidpp_short(feature_index, func_index, params).map(Some)
    }

    fn get(&mut self, cmd: u8, payload: &[u8]) -> Result<Vec<u8>, HidError> {
        self.send_hidpp(cmd, 0, payload)
    }

    fn set(&mut self, cmd: u8, payload: &[u8]) -> Result<(bool, Vec<u8>), HidError> {
        let resp = self.send_hidpp(cmd, 0, payload)?;
        Ok((true, resp))
    }

    fn long_set(&mut self, cmd: u8, payload: &[u8]) -> Result<(bool, Vec<u8>), HidError> {
        let resp = self.send_hidpp(cmd, 0, payload)?;
        Ok((true, resp))
    }

    fn long_raw(&mut self, payload: &[u8]) -> Result<Vec<u8>, HidError> {
        if payload.len() < 2 {
            return Err(HidError::BadReply("raw HID++ payload needs feature and function".into()));
        }
        self.send_hidpp(payload[0], payload[1], &payload[2..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::find_all_config;

    #[test]
    fn builds_hidpp_long_frame() {
        let frame = Device::hidpp_long_frame(0x00, 0x00, &[0x22, 0x01]);
        assert_eq!(frame.len(), 20);
        assert_eq!(&frame[..6], &[0x11, 0x01, 0x00, 0x0f, 0x22, 0x01]);
    }

    #[test]
    fn builds_hidpp_func_frame() {
        let frame = Device::hidpp_long_frame(0x07, 0x02, &[0x00, 0x04, 0xb0]);
        assert_eq!(&frame[..7], &[0x11, 0x01, 0x07, 0x2f, 0x00, 0x04, 0xb0]);
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and sends a read-only HID++ root feature lookup"]
    fn live_hidpp_probe() {
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                d.probe_hidpp_root()?;
                Ok(())
            }) {
                Ok(()) => return,
                Err(e) => failures.push(format!("{} {:04x}:{:04x} usage {:04x}: {e}", info.node, info.vid, info.pid, info.usage_page)),
            }
        }
        panic!("no candidate answered HID++ root probe:\n{}", failures.join("\n"));
    }
}
