use super::*;
use crate::hid::HidError;

struct FakeHid {
    dpi: u16,
    rate_ms: u8,
}

impl FakeHid {
    fn new() -> Self {
        FakeHid { dpi: 800, rate_ms: 1 }
    }
}

impl Hid for FakeHid {
    fn hidpp(&mut self, feature_id: u16, func_index: u8, params: &[u8]) -> Result<Option<Vec<u8>>, HidError> {
        let resp = match (feature_id, func_index) {
            (0x0003, 0x00) => vec![0x11, 0x01, 0x02, 0x0f, 1],
            (0x0003, 0x01) => vec![0x11, 0x01, 0x02, 0x1f, 1, b'M', b'P', b'M', 1, 2, 0, 34],
            (0x1000, 0x00) => vec![0x11, 0x01, 0x03, 0x0f, 87, 50, 0],
            (0x2201, 0x01) => vec![0x11, 0x01, 0x04, 0x1f, 0, 100, 0x2e, 0xe0, 0xe0, 50],
            (0x2201, 0x02) => vec![0x11, 0x01, 0x04, 0x2f, 0, (self.dpi >> 8) as u8, self.dpi as u8, 0xe0, 50, 0x2e, 0xe0],
            (0x2201, 0x03) => {
                if params.len() >= 3 {
                    self.dpi = ((params[1] as u16) << 8) | params[2] as u16;
                }
                vec![0x11, 0x01, 0x04, 0x3f, 0, (self.dpi >> 8) as u8, self.dpi as u8]
            }
            (0x8060, 0x00) => vec![0x11, 0x01, 0x05, 0x0f, 0x0f],
            (0x8060, 0x01) => vec![0x11, 0x01, 0x05, 0x1f, self.rate_ms],
            (0x8060, 0x02) => {
                if let Some(ms) = params.first() {
                    self.rate_ms = *ms;
                }
                vec![0x11, 0x01, 0x05, 0x2f, self.rate_ms]
            }
            (0x1b04, 0x00) => vec![0x10, 0x01, 0x06, 0x0f, 2],
            (0x1b04, 0x01) => {
                let index = params.first().copied().unwrap_or(0);
                match index {
                    0 => vec![0x10, 0x01, 0x06, 0x1f, 0x00, 0x50, 0x00, 0x50, 0x11, 0, 0, 0, 0],
                    _ => vec![0x10, 0x01, 0x06, 0x1f, 0x00, 0x53, 0x00, 0x53, 0x11, 1, 0, 0, 0],
                }
            }
            (0x1b04, 0x02) => {
                let cid = if params.len() >= 2 { ((params[0] as u16) << 8) | params[1] as u16 } else { 0 };
                let remap = if cid == 0x0053 { 0x0050 } else { cid };
                vec![0x10, 0x01, 0x06, 0x2f, 0, 0, 0x05, (remap >> 8) as u8, remap as u8]
            }
            _ => return Ok(None),
        };
        Ok(Some(resp))
    }

    fn hidpp_short(&mut self, feature_id: u16, func_index: u8, params: &[u8]) -> Result<Option<Vec<u8>>, HidError> {
        self.hidpp(feature_id, func_index, params)
    }

    fn get(&mut self, _cmd: u8, _payload: &[u8]) -> Result<Vec<u8>, HidError> {
        panic!("checkpoint worker must not use old Squeak get path")
    }

    fn set(&mut self, _cmd: u8, _payload: &[u8]) -> Result<(bool, Vec<u8>), HidError> {
        panic!("checkpoint worker must not use old Squeak set path")
    }

    fn long_set(&mut self, _cmd: u8, _payload: &[u8]) -> Result<(bool, Vec<u8>), HidError> {
        panic!("checkpoint worker must not use old Squeak long_set path")
    }

    fn long_raw(&mut self, _payload: &[u8]) -> Result<Vec<u8>, HidError> {
        panic!("checkpoint worker must not use old Squeak long_raw path")
    }
}

#[test]
fn read_all_reports_next_slice() {
    let mut h = FakeHid::new();
    let u = handle(Cmd::ReadAll, &mut h);
    match u.as_slice() {
        [Update::Settings(settings)] => {
            assert_eq!(settings.battery.percent, 87);
            assert_eq!(settings.dpi.presets[0], 800);
            assert_eq!(settings.polling.levels[0], 0);
        }
        _ => panic!("expected one Settings update"),
    }
}

#[test]
fn read_buttons_reports_next_slice() {
    let mut h = FakeHid::new();
    let u = handle(Cmd::ReadButtons, &mut h);
    match u.as_slice() {
        [Update::Buttons(buttons)] => {
            assert_eq!(buttons.len(), 2);
            assert_eq!(buttons[0].display_type, "0x1b04");
            assert!(buttons[1].label.contains("remap=0x0050"));
        }
        _ => panic!("expected button inventory"),
    }
}

#[test]
fn dpi_write_refreshes_settings() {
    let mut h = FakeHid::new();
    let u = handle(Cmd::SetDpi { index: 0, value: 1200 }, &mut h);
    match u.as_slice() {
        [Update::Written { ok: true, msg }, Update::Settings(settings)] => {
            assert!(msg.contains("DPI set to 1200"));
            assert_eq!(settings.dpi.presets[0], 1200);
        }
        _ => panic!("expected successful write and refreshed settings"),
    }
}

#[test]
fn polling_write_is_noop_until_verified() {
    let mut h = FakeHid::new();
    let u = handle(Cmd::SetRate { hz: 250 }, &mut h);
    match u.as_slice() {
        [Update::Written { ok: false, msg }] => {
            assert!(msg.contains("polling writes are disabled"));
        }
        _ => panic!("expected polling no-op"),
    }
}
