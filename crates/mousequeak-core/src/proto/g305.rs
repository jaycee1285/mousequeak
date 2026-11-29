//! Read-only Logitech G305 HID++ feature layer.

use crate::hid::{Hid, HidError};
use crate::proto::block::{
    Battery, Debounce, Dpi, Polling, Profile, Scroll, Sensor, Settings, Wake,
};
use crate::proto::buttons::ButtonInfo;

const FEATURE_FIRMWARE: u16 = 0x0003;
const FEATURE_BATTERY: u16 = 0x1000;
const FEATURE_DPI: u16 = 0x2201;
const FEATURE_REPORT_RATE: u16 = 0x8060;
const FEATURE_KBD_REPROGRAMMABLE_KEYS: u16 = 0x1B00;
const FEATURE_SPECIAL_KEYS_BUTTONS: u16 = 0x1B04;
const FEATURE_ONBOARD_PROFILES: u16 = 0x8100;

pub const REPORT_RATES_HZ: [u32; 4] = [1000, 500, 250, 125];

const FUNC_FW_GET_COUNT: u8 = 0x00;
const FUNC_FW_GET_INFO: u8 = 0x01;
const FUNC_BATTERY_GET_STATUS: u8 = 0x00;
const FUNC_DPI_GET_LIST: u8 = 0x01;
const FUNC_DPI_GET_CURRENT: u8 = 0x02;
const FUNC_DPI_SET_CURRENT: u8 = 0x03;
const FUNC_RATE_GET_SUPPORTED: u8 = 0x00;
const FUNC_RATE_GET_CURRENT: u8 = 0x01;
const FUNC_RATE_SET_CURRENT: u8 = 0x02;
const FUNC_BUTTON_GET_COUNT: u8 = 0x00;
const FUNC_BUTTON_GET_INFO: u8 = 0x01;
const FUNC_BUTTON_GET_REPORTING: u8 = 0x02;
const FUNC_ONBOARD_GET_PROFILES_DESC: u8 = 0x00;
const FUNC_ONBOARD_MEMORY_READ: u8 = 0x05;

const SENSOR_INDEX: u8 = 0x00;

#[derive(Clone, Debug)]
pub struct ReadModel {
    pub settings: Settings,
    pub firmware: String,
}

#[derive(Clone, Debug)]
struct DpiRead {
    current: u16,
    supported: Vec<u16>,
    max: u16,
    step: u16,
}

#[derive(Clone, Debug)]
struct RateRead {
    current_hz: u32,
    supported_hz: Vec<u32>,
}

pub fn read_model(dev: &mut dyn Hid) -> Result<ReadModel, HidError> {
    let firmware = read_firmware(dev).unwrap_or_else(|_| "?".into());
    let battery = read_battery(dev).unwrap_or(Battery {
        percent: 0,
        charging: false,
    });
    let dpi = read_dpi(dev)?;
    let polling = read_polling(dev).unwrap_or(RateRead {
        current_hz: 0,
        supported_hz: Vec::new(),
    });

    Ok(ReadModel {
        settings: Settings {
            profile: Profile { current: 0, count: 1 },
            dpi: Dpi {
                active_levels: [0, 0, 0],
                presets: presets_from_dpi(&dpi),
                count: 1,
                max: dpi.max,
                step: dpi.step.min(u8::MAX as u16) as u8,
            },
            polling: Polling {
                levels: [rate_code(polling.current_hz), 0, 0],
                rate_codes: polling.supported_hz.iter().copied().map(rate_code).collect(),
                count: polling.supported_hz.len() as u8,
            },
            sensor: Sensor {
                lod: 0,
                wave: 0,
                line: 0,
                motion_sync: 0,
                scroll_dir: 0,
                fps20k: 0,
                angle: 0,
            },
            debounce: Debounce {
                value: 0,
                values: [0; 10],
            },
            scroll: Scroll {
                speed: 0,
                inertia: 0,
                spl: 0,
            },
            sleep_min: 0,
            battery,
            wake: Wake {
                key: false,
                scroll: false,
                mv: false,
                side_scroll: false,
            },
            support_flags: 0,
        },
        firmware,
    })
}

pub fn read_firmware(dev: &mut dyn Hid) -> Result<String, HidError> {
    let Some(count_resp) = dev.hidpp(FEATURE_FIRMWARE, FUNC_FW_GET_COUNT, &[])? else {
        return Ok("?".into());
    };
    let count = count_resp.get(4).copied().unwrap_or(0);
    for entity in 0..count {
        let Some(resp) = dev.hidpp(FEATURE_FIRMWARE, FUNC_FW_GET_INFO, &[entity])? else {
            continue;
        };
        if resp.len() < 12 {
            continue;
        }
        let prefix = String::from_utf8_lossy(&resp[5..8])
            .trim_matches(char::from(0))
            .to_string();
        let major = resp[8];
        let minor = resp[9];
        let build = ((resp[10] as u16) << 8) | resp[11] as u16;
        if !prefix.is_empty() {
            return Ok(format!("{prefix} {major}.{:02} build {build:04}", minor));
        }
        return Ok(format!("{major}.{:02} build {build:04}", minor));
    }
    Ok("?".into())
}

pub fn set_current_dpi(dev: &mut dyn Hid, dpi: u16) -> Result<u16, HidError> {
    if !(100..=12_000).contains(&dpi) || dpi % 50 != 0 {
        return Err(HidError::BadReply(format!("DPI {dpi} out of range 100..12000 step 50")));
    }
    let hi = (dpi >> 8) as u8;
    let lo = dpi as u8;

    let params = [SENSOR_INDEX, hi, lo];
    let mut attempts = Vec::new();

    let Some(resp) = dev.hidpp(FEATURE_DPI, FUNC_DPI_SET_CURRENT, &params)? else {
        return Err(HidError::BadReply("DPI feature not supported".into()));
    };
    let echoed = if resp.len() >= 7 {
        Some(((resp[5] as u16) << 8) | resp[6] as u16)
    } else {
        None
    };
    let after = read_dpi(dev)?;
    if after.current == dpi {
        return Ok(after.current);
    }
    if matches!(echoed, Some(0)) {
        attempts.push(format!(
            "sensor-dpi params={params:02x?} resp={resp:02x?} echoed=0 read={}",
            after.current
        ));
    } else {
        attempts.push(format!(
            "sensor-dpi params={params:02x?} resp={resp:02x?} echoed={echoed:?} read={}",
            after.current
        ));
    }

    Err(HidError::BadReply(format!(
        "DPI set unconfirmed: wanted {dpi}; {}",
        attempts.join("; ")
    )))
}

fn read_battery(dev: &mut dyn Hid) -> Result<Battery, HidError> {
    let Some(resp) = dev.hidpp(FEATURE_BATTERY, FUNC_BATTERY_GET_STATUS, &[])? else {
        return Err(HidError::BadReply("battery feature not supported".into()));
    };
    if resp.len() < 7 {
        return Err(HidError::BadReply("battery response too short".into()));
    }
    Ok(Battery {
        percent: resp[4].min(100),
        charging: matches!(resp[6], 1 | 2 | 4 | 7),
    })
}

fn read_dpi(dev: &mut dyn Hid) -> Result<DpiRead, HidError> {
    let Some(current_resp) = dev.hidpp(FEATURE_DPI, FUNC_DPI_GET_CURRENT, &[SENSOR_INDEX])? else {
        return Err(HidError::BadReply("DPI feature not supported".into()));
    };
    if current_resp.len() < 6 {
        return Err(HidError::BadReply("DPI current response too short".into()));
    }
    let current = if current_resp[4] == SENSOR_INDEX && current_resp.len() >= 7 {
        be16(current_resp[5], current_resp[6])
    } else {
        be16(current_resp[4], current_resp[5])
    };

    let mut supported = Vec::new();
    let mut max = 12_000;
    let mut step = 50;
    if current_resp[4] == SENSOR_INDEX && current_resp.len() >= 11 {
        step = current_resp[8].max(1) as u16;
        max = be16(current_resp[9], current_resp[10]);
    }
    if let Some(list_resp) = dev.hidpp(FEATURE_DPI, FUNC_DPI_GET_LIST, &[SENSOR_INDEX])? {
        let params = list_resp.get(4..).unwrap_or(&[]);
        if params.first() == Some(&0xe8) && params.len() >= 7 {
            max = be16(params[3], params[4]);
            step = be16(params[5], params[6]).max(1);
        } else if params.len() >= 4 {
            for pair in params.chunks(2) {
                if pair.len() < 2 {
                    break;
                }
                let val = be16(pair[0], pair[1]);
                if val == 0 {
                    break;
                }
                if (100..=12_000).contains(&val) && val % 50 == 0 {
                    supported.push(val);
                }
            }
            if supported.len() > 1 && let Some(hi) = supported.iter().max() {
                max = *hi;
            }
        }
    }

    Ok(DpiRead {
        current,
        supported,
        max,
        step,
    })
}

fn read_polling(dev: &mut dyn Hid) -> Result<RateRead, HidError> {
    let Some(current_resp) = dev.hidpp(FEATURE_REPORT_RATE, FUNC_RATE_GET_CURRENT, &[])? else {
        return Err(HidError::BadReply("report-rate feature not supported".into()));
    };
    if current_resp.len() < 5 {
        return Err(HidError::BadReply("report-rate current response too short".into()));
    }
    let current_hz = ms_to_hz(current_resp[4]);

    let supported_hz = match dev.hidpp(FEATURE_REPORT_RATE, FUNC_RATE_GET_SUPPORTED, &[])? {
        Some(resp) if resp.len() >= 5 => {
            let mask = resp[4];
            let mut out = Vec::new();
            for (bit, ms) in [(0, 8), (1, 4), (2, 2), (3, 1)] {
                if mask & (1 << bit) != 0 {
                    out.push(ms_to_hz(ms));
                }
            }
            out
        }
        _ => Vec::new(),
    };

    Ok(RateRead {
        current_hz,
        supported_hz,
    })
}

pub fn set_report_rate(dev: &mut dyn Hid, hz: u32) -> Result<u32, HidError> {
    let ms = hz_to_ms(hz)
        .ok_or_else(|| HidError::BadReply(format!("unsupported report rate {hz}; choose 125/250/500/1000")))?;
    let set_resp = match dev.hidpp_short(FEATURE_REPORT_RATE, FUNC_RATE_SET_CURRENT, &[ms]) {
        Ok(Some(resp)) => Some(resp),
        Ok(None) => return Err(HidError::BadReply("report-rate feature not supported".into())),
        Err(HidError::Timeout(_)) => None,
        Err(e) => return Err(e),
    };
    let after = read_polling(dev)?;
    if after.current_hz == hz {
        return Ok(after.current_hz);
    }
    Err(HidError::BadReply(format!(
        "report-rate set unconfirmed: wanted {hz} Hz ({ms} ms); resp={set_resp:02x?} read={} Hz",
        after.current_hz
    )))
}

pub fn read_buttons(dev: &mut dyn Hid) -> Result<Vec<ButtonInfo>, HidError> {
    match read_special_key_buttons(dev) {
        Ok(buttons) => Ok(buttons),
        Err(special_err) => match read_reprogrammable_keys(dev) {
            Ok(buttons) => Ok(buttons),
            Err(reprog_err) => read_onboard_profile_buttons(dev).map_err(|onboard_err| {
                HidError::BadReply(format!(
                    "button inventory failed: 0x1b04={special_err}; 0x1b00={reprog_err}; 0x8100={onboard_err}"
                ))
            }),
        },
    }
}

fn read_special_key_buttons(dev: &mut dyn Hid) -> Result<Vec<ButtonInfo>, HidError> {
    let Some(count_resp) = hidpp_short_or_long(dev, FEATURE_SPECIAL_KEYS_BUTTONS, FUNC_BUTTON_GET_COUNT, &[])? else {
        return Err(HidError::BadReply("feature not supported".into()));
    };
    let Some(&count) = count_resp.get(4) else {
        return Err(HidError::BadReply("button count response too short".into()));
    };

    let mut buttons = Vec::new();
    for index in 0..count {
        let Some(info) = hidpp_short_or_long(dev, FEATURE_SPECIAL_KEYS_BUTTONS, FUNC_BUTTON_GET_INFO, &[index])? else {
            continue;
        };
        if info.len() < 13 {
            continue;
        }
        let control_id = be16(info[4], info[5]);
        let task_id = be16(info[6], info[7]);
        let flags = info[8];
        let position = info[9];
        let group = info[10];
        let group_mask = info[11];
        let raw_xy = info[12] & 0x01 != 0;

        let params = [(control_id >> 8) as u8, control_id as u8];
        let reporting = hidpp_short_or_long(dev, FEATURE_SPECIAL_KEYS_BUTTONS, FUNC_BUTTON_GET_REPORTING, &params)?;
        let (report_flags, remapped) = match reporting {
            Some(resp) if resp.len() >= 9 => (resp[6], be16(resp[7], resp[8])),
            _ => (0, 0),
        };
        let divert = report_flags & 0x01 != 0;
        let persist = report_flags & 0x04 != 0;
        let report_raw_xy = report_flags & 0x10 != 0;

        buttons.push(ButtonInfo {
            id: index,
            type_id: flags,
            data: remapped as u32,
            display_type: "0x1b04".into(),
            label: format!(
                "cid=0x{control_id:04x} task=0x{task_id:04x} remap=0x{remapped:04x} flags=0x{flags:02x} pos={position} grp={group}/{group_mask:02x} raw={} report={}{}{}",
                yes_no(raw_xy),
                if divert { "divert " } else { "" },
                if persist { "persist " } else { "" },
                if report_raw_xy { "raw_xy" } else { "" },
            )
            .trim_end()
            .to_string(),
        });
    }

    Ok(buttons)
}

fn read_reprogrammable_keys(dev: &mut dyn Hid) -> Result<Vec<ButtonInfo>, HidError> {
    let Some(count_resp) = hidpp_short_or_long(dev, FEATURE_KBD_REPROGRAMMABLE_KEYS, FUNC_BUTTON_GET_COUNT, &[])? else {
        return Err(HidError::BadReply("feature not supported".into()));
    };
    let Some(&count) = count_resp.get(4) else {
        return Err(HidError::BadReply("button count response too short".into()));
    };

    let mut buttons = Vec::new();
    for index in 0..count {
        let Some(info) = hidpp_short_or_long(dev, FEATURE_KBD_REPROGRAMMABLE_KEYS, FUNC_BUTTON_GET_INFO, &[index])? else {
            continue;
        };
        if info.len() < 9 {
            continue;
        }
        let control_id = be16(info[4], info[5]);
        let task_id = be16(info[6], info[7]);
        let flags = info[8];

        buttons.push(ButtonInfo {
            id: index,
            type_id: flags,
            data: control_id as u32,
            display_type: "0x1b00".into(),
            label: format!("cid=0x{control_id:04x} task=0x{task_id:04x} flags=0x{flags:02x}"),
        });
    }

    Ok(buttons)
}

fn read_onboard_profile_buttons(dev: &mut dyn Hid) -> Result<Vec<ButtonInfo>, HidError> {
    let Some(desc) = dev.hidpp(FEATURE_ONBOARD_PROFILES, FUNC_ONBOARD_GET_PROFILES_DESC, &[])? else {
        return Err(HidError::BadReply("feature not supported".into()));
    };
    if desc.len() < 20 {
        return Err(HidError::BadReply(format!("descriptor response too short: {desc:02x?}")));
    }
    let p = &desc[4..20];
    let rom_profile_count = p[4].max(1);
    let button_count = p[5].min(16);
    let sector_size = be16(p[7], p[8]);

    let dir = read_onboard_sector(dev, 0x0000, sector_size);
    let profile_sector = match dir {
        Ok(dir) if sector_valid(&dir) => {
            let addr = be16(dir[0], dir[1]);
            if addr == 0xffff { 0x0101 } else { addr }
        }
        _ => 0x0101,
    };
    let max_rom_sector = 0x0100 + rom_profile_count as u16;
    let profile_sector = profile_sector.clamp(0x0101, max_rom_sector);
    let profile = read_onboard_sector(dev, profile_sector, sector_size)?;

    let mut buttons = Vec::new();
    for index in 0..button_count as usize {
        let off = 32 + index * 4;
        if off + 4 > profile.len() {
            break;
        }
        let raw = &profile[off..off + 4];
        buttons.push(ButtonInfo {
            id: index as u8,
            type_id: raw[0],
            data: be16(raw[2], raw[3]) as u32,
            display_type: "0x8100".into(),
            label: profile_button_label(raw),
        });
    }

    Ok(buttons)
}

fn read_onboard_sector(dev: &mut dyn Hid, sector: u16, sector_size: u16) -> Result<Vec<u8>, HidError> {
    let mut data = vec![0u8; sector_size as usize];
    let mut offset = 0u16;
    while offset < sector_size {
        if sector_size - offset < 16 {
            offset = sector_size - 16;
        }
        let params = [
            (sector >> 8) as u8,
            sector as u8,
            (offset >> 8) as u8,
            offset as u8,
        ];
        let Some(resp) = dev.hidpp(FEATURE_ONBOARD_PROFILES, FUNC_ONBOARD_MEMORY_READ, &params)? else {
            return Err(HidError::BadReply("feature not supported".into()));
        };
        if resp.len() < 20 {
            return Err(HidError::BadReply(format!(
                "sector read response too short at sector 0x{sector:04x} offset {offset}: {resp:02x?}"
            )));
        }
        data[offset as usize..offset as usize + 16].copy_from_slice(&resp[4..20]);
        offset += 16;
    }
    Ok(data)
}

fn sector_valid(data: &[u8]) -> bool {
    data.len() >= 4 && data.iter().any(|&b| b != 0xff) && data[0] != 0xff
}

fn profile_button_label(raw: &[u8]) -> String {
    match raw {
        [0x80, 0x01, hi, lo] => mouse_button_label(be16(*hi, *lo)).into(),
        [0x80, 0x02, modifier, key] => format!("keyboard mod=0x{modifier:02x} key=0x{key:02x}"),
        [0x80, 0x03, hi, lo] => format!("consumer 0x{:04x}", be16(*hi, *lo)),
        [0x90, special, _, profile] => format!("{} profile={profile}", special_button_label(*special)),
        [0xff, ..] => "disabled".into(),
        [0x00, page, zero, offset] => format!("macro page={page} zero={zero} offset={offset}"),
        [a, b, c, d] => format!("raw [{a:02x}, {b:02x}, {c:02x}, {d:02x}]"),
        _ => "raw".into(),
    }
}

fn mouse_button_label(flags: u16) -> &'static str {
    match flags {
        0x0001 => "left",
        0x0002 => "right",
        0x0004 => "middle",
        0x0008 => "back",
        0x0010 => "forward",
        _ => "mouse",
    }
}

fn special_button_label(code: u8) -> &'static str {
    match code {
        0x01 => "tilt left",
        0x02 => "tilt right",
        0x03 => "next DPI",
        0x04 => "previous DPI",
        0x05 => "cycle DPI",
        0x06 => "default DPI",
        0x07 => "DPI shift",
        0x08 => "next profile",
        0x09 => "previous profile",
        0x0a => "cycle profile",
        0x0b => "G-shift",
        0x0c => "battery indicator",
        0x0d => "enable profile",
        0x0e => "performance switch",
        0x0f => "host switch",
        0x10 => "scroll down",
        0x11 => "scroll up",
        _ => "special",
    }
}

fn hidpp_short_or_long(
    dev: &mut dyn Hid,
    feature_id: u16,
    func_index: u8,
    params: &[u8],
) -> Result<Option<Vec<u8>>, HidError> {
    match dev.hidpp_short(feature_id, func_index, params) {
        Err(HidError::Timeout(_)) => dev.hidpp(feature_id, func_index, params),
        other => other,
    }
}

fn presets_from_dpi(dpi: &DpiRead) -> [u16; 5] {
    let mut presets = [0; 5];
    presets[0] = dpi.current;
    for (slot, value) in presets.iter_mut().skip(1).zip(dpi.supported.iter().copied()) {
        *slot = value;
    }
    presets
}

fn rate_code(hz: u32) -> u8 {
    match hz {
        1000 => 0,
        500 => 1,
        250 => 2,
        125 => 3,
        _ => 0,
    }
}

pub fn report_rate_hz_from_code(code: u8) -> Option<u32> {
    REPORT_RATES_HZ.get(code as usize).copied()
}

pub fn report_rate_code_from_hz(hz: u32) -> Option<u8> {
    REPORT_RATES_HZ.iter().position(|&rate| rate == hz).map(|i| i as u8)
}

fn ms_to_hz(ms: u8) -> u32 {
    match ms {
        1 => 1000,
        2 => 500,
        4 => 250,
        8 => 125,
        _ => 0,
    }
}

fn hz_to_ms(hz: u32) -> Option<u8> {
    match hz {
        1000 => Some(1),
        500 => Some(2),
        250 => Some(4),
        125 => Some(8),
        _ => None,
    }
}

fn be16(hi: u8, lo: u8) -> u16 {
    ((hi as u16) << 8) | lo as u16
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::{Device, find_all_config};

    #[test]
    fn maps_report_rate_ms_to_squeak_codes() {
        assert_eq!(rate_code(1000), 0);
        assert_eq!(rate_code(500), 1);
        assert_eq!(rate_code(250), 2);
        assert_eq!(rate_code(125), 3);
    }

    #[test]
    fn maps_report_rate_codes_to_hz() {
        assert_eq!(report_rate_hz_from_code(0), Some(1000));
        assert_eq!(report_rate_hz_from_code(1), Some(500));
        assert_eq!(report_rate_hz_from_code(2), Some(250));
        assert_eq!(report_rate_hz_from_code(3), Some(125));
        assert_eq!(report_rate_code_from_hz(500), Some(1));
        assert_eq!(report_rate_code_from_hz(2000), None);
    }

    #[test]
    fn maps_report_rate_hz_to_ms() {
        assert_eq!(hz_to_ms(1000), Some(1));
        assert_eq!(hz_to_ms(500), Some(2));
        assert_eq!(hz_to_ms(250), Some(4));
        assert_eq!(hz_to_ms(125), Some(8));
        assert_eq!(hz_to_ms(2000), None);
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and sends read-only HID++ feature requests"]
    fn live_read_model() {
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                let dpi_current = d.hidpp(FEATURE_DPI, FUNC_DPI_GET_CURRENT, &[SENSOR_INDEX])?;
                let dpi_list = d.hidpp(FEATURE_DPI, FUNC_DPI_GET_LIST, &[SENSOR_INDEX])?;
                let rate_current = d.hidpp(FEATURE_REPORT_RATE, FUNC_RATE_GET_CURRENT, &[])?;
                let rate_supported = d.hidpp(FEATURE_REPORT_RATE, FUNC_RATE_GET_SUPPORTED, &[])?;
                eprintln!("raw dpi_current={dpi_current:02x?}");
                eprintln!("raw dpi_list={dpi_list:02x?}");
                eprintln!("raw rate_current={rate_current:02x?}");
                eprintln!("raw rate_supported={rate_supported:02x?}");
                read_model(&mut d)
            }) {
                Ok(model) => {
                    eprintln!(
                        "{} {:04x}:{:04x}: fw={} battery={} dpi={} polling_code={}",
                        info.node,
                        info.vid,
                        info.pid,
                        model.firmware,
                        model.settings.battery.percent,
                        model.settings.dpi.presets[0],
                        model.settings.polling.levels[0]
                    );
                    return;
                }
                Err(e) => failures.push(format!("{} {:04x}:{:04x} usage {:04x}: {e}", info.node, info.vid, info.pid, info.usage_page)),
            }
        }
        panic!("no candidate produced G305 read model:\n{}", failures.join("\n"));
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and writes the current DPI value back to itself"]
    fn live_dpi_write_same_value() {
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                let before = read_model(&mut d)?;
                let current = before.settings.dpi.presets[0];
                let after = set_current_dpi(&mut d, current)?;
                Ok((current, after))
            }) {
                Ok((before, after)) => {
                    eprintln!("{} {:04x}:{:04x}: DPI {before} -> {after}", info.node, info.vid, info.pid);
                    assert_eq!(before, after);
                    return;
                }
                Err(e) => failures.push(format!("{} {:04x}:{:04x} usage {:04x}: {e}", info.node, info.vid, info.pid, info.usage_page)),
            }
        }
        panic!("no candidate completed same-DPI write:\n{}", failures.join("\n"));
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and writes MOUSEQUEAK_TEST_DPI"]
    fn live_set_dpi_from_env() {
        let value: u16 = std::env::var("MOUSEQUEAK_TEST_DPI")
            .expect("set MOUSEQUEAK_TEST_DPI")
            .parse()
            .expect("MOUSEQUEAK_TEST_DPI must be a u16");
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                let before = read_model(&mut d)?.settings.dpi.presets[0];
                let after = set_current_dpi(&mut d, value)?;
                Ok((before, after))
            }) {
                Ok((before, after)) => {
                    eprintln!("{} {:04x}:{:04x}: DPI {before} -> {after}", info.node, info.vid, info.pid);
                    assert_eq!(after, value);
                    return;
                }
                Err(e) => failures.push(format!("{} {:04x}:{:04x} usage {:04x}: {e}", info.node, info.vid, info.pid, info.usage_page)),
            }
        }
        panic!("no candidate completed DPI write:\n{}", failures.join("\n"));
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and writes MOUSEQUEAK_TEST_RATE_HZ"]
    fn live_set_rate_from_env() {
        let hz: u32 = std::env::var("MOUSEQUEAK_TEST_RATE_HZ")
            .expect("set MOUSEQUEAK_TEST_RATE_HZ")
            .parse()
            .expect("MOUSEQUEAK_TEST_RATE_HZ must be a u32");
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                let before = read_model(&mut d)?.settings.polling.levels[0];
                let after = set_report_rate(&mut d, hz)?;
                Ok((before, after))
            }) {
                Ok((before, after)) => {
                    eprintln!(
                        "{} {:04x}:{:04x}: polling code {before} -> {after} Hz",
                        info.node, info.vid, info.pid
                    );
                    assert_eq!(after, hz);
                    return;
                }
                Err(e) => failures.push(format!(
                    "{} {:04x}:{:04x} usage {:04x}: {e}",
                    info.node, info.vid, info.pid, info.usage_page
                )),
            }
        }
        panic!(
            "no candidate completed report-rate write:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and reads 0x1b04/0x1b00 button inventory"]
    fn live_read_buttons_inventory() {
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                let b = read_buttons(&mut d)?;
                Ok(b)
            }) {
                Ok(buttons) => {
                    eprintln!(
                        "{} {:04x}:{:04x}: {} button controls",
                        info.node,
                        info.vid,
                        info.pid,
                        buttons.len()
                    );
                    for button in buttons {
                        eprintln!(
                            "  {:>2} {} {}",
                            button.id, button.display_type, button.label
                        );
                    }
                    return;
                }
                Err(e) => failures.push(format!(
                    "{} {:04x}:{:04x} usage {:04x}: {e}",
                    info.node, info.vid, info.pid, info.usage_page
                )),
            }
        }
        panic!(
            "no candidate produced button inventory:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and reads 0x8100 onboard profile descriptor"]
    fn live_read_onboard_profile_descriptor() {
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                let Some(resp) = d.hidpp(FEATURE_ONBOARD_PROFILES, FUNC_ONBOARD_GET_PROFILES_DESC, &[])? else {
                    return Err(HidError::BadReply("0x8100 onboard profiles feature not supported".into()));
                };
                if resp.len() < 20 {
                    return Err(HidError::BadReply(format!("0x8100 descriptor response too short: {resp:02x?}")));
                }
                Ok(resp)
            }) {
                Ok(resp) => {
                    let p = &resp[4..20];
                    let sector_size = be16(p[7], p[8]);
                    eprintln!(
                        "{} {:04x}:{:04x}: 0x8100 desc raw={resp:02x?}",
                        info.node, info.vid, info.pid
                    );
                    eprintln!(
                        "  memory_model={} profile_format={} macro_format={} profiles={} rom_profiles={} buttons={} sectors={} sector_size={} layout=0x{:02x} info=0x{:02x}",
                        p[0], p[1], p[2], p[3], p[4], p[5], p[6], sector_size, p[9], p[10]
                    );
                    return;
                }
                Err(e) => failures.push(format!(
                    "{} {:04x}:{:04x} usage {:04x}: {e}",
                    info.node, info.vid, info.pid, info.usage_page
                )),
            }
        }
        panic!(
            "no candidate produced onboard profile descriptor:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    #[ignore = "opens local Logitech hidraw and reads 0x8100 profile directory/profile buttons"]
    fn live_read_onboard_profile_buttons() {
        let candidates = find_all_config();
        assert!(!candidates.is_empty(), "no Logitech G305/G304 candidates found");
        let mut failures = Vec::new();
        for info in candidates {
            match Device::open(&info.node).and_then(|mut d| {
                let Some(desc) = d.hidpp(FEATURE_ONBOARD_PROFILES, FUNC_ONBOARD_GET_PROFILES_DESC, &[])? else {
                    return Err(HidError::BadReply("0x8100 onboard profiles feature not supported".into()));
                };
                if desc.len() < 20 {
                    return Err(HidError::BadReply(format!("0x8100 descriptor response too short: {desc:02x?}")));
                }
                let p = &desc[4..20];
                let profile_count = p[3].max(1);
                let rom_profile_count = p[4].max(1);
                let button_count = p[5].min(16);
                let sector_size = be16(p[7], p[8]);

                let dir = read_onboard_sector(&mut d, 0x0000, sector_size);
                let profile_sector = match dir {
                    Ok(dir) if sector_valid(&dir) => {
                        let addr = be16(dir[0], dir[1]);
                        if addr == 0xffff { 0x0101 } else { addr }
                    }
                    _ => 0x0101,
                };
                let max_rom_sector = 0x0100 + rom_profile_count as u16;
                let profile_sector = profile_sector.clamp(0x0101, max_rom_sector);
                let profile = read_onboard_sector(&mut d, profile_sector, sector_size)?;
                Ok((profile_count, rom_profile_count, button_count, sector_size, profile_sector, profile))
            }) {
                Ok((profile_count, rom_profile_count, button_count, sector_size, profile_sector, profile)) => {
                    eprintln!(
                        "{} {:04x}:{:04x}: profiles={} rom_profiles={} buttons={} sector_size={} profile_sector=0x{profile_sector:04x}",
                        info.node, info.vid, info.pid, profile_count, rom_profile_count, button_count, sector_size
                    );
                    eprintln!(
                        "  profile head: report_ms={} default_dpi_idx={} shifted_dpi_idx={} dpi_bytes={:02x?}",
                        profile[0],
                        profile[1],
                        profile[2],
                        &profile[3..13]
                    );
                    for i in 0..button_count as usize {
                        let off = 32 + i * 4;
                        let b = &profile[off..off + 4];
                        eprintln!("  button {i}: raw={b:02x?} {}", describe_profile_button(b));
                    }
                    return;
                }
                Err(e) => failures.push(format!(
                    "{} {:04x}:{:04x} usage {:04x}: {e}",
                    info.node, info.vid, info.pid, info.usage_page
                )),
            }
        }
        panic!(
            "no candidate produced onboard profile buttons:\n{}",
            failures.join("\n")
        );
    }

    fn read_onboard_sector(dev: &mut Device, sector: u16, sector_size: u16) -> Result<Vec<u8>, HidError> {
        let mut data = vec![0u8; sector_size as usize];
        let mut offset = 0u16;
        while offset < sector_size {
            if sector_size - offset < 16 {
                offset = sector_size - 16;
            }
            let params = [
                (sector >> 8) as u8,
                sector as u8,
                (offset >> 8) as u8,
                offset as u8,
            ];
            let Some(resp) = dev.hidpp(FEATURE_ONBOARD_PROFILES, 0x05, &params)? else {
                return Err(HidError::BadReply("0x8100 onboard profiles feature not supported".into()));
            };
            if resp.len() < 20 {
                return Err(HidError::BadReply(format!(
                    "0x8100 sector read response too short at sector 0x{sector:04x} offset {offset}: {resp:02x?}"
                )));
            }
            data[offset as usize..offset as usize + 16].copy_from_slice(&resp[4..20]);
            offset += 16;
        }
        Ok(data)
    }

    fn sector_valid(data: &[u8]) -> bool {
        data.len() >= 4 && data.iter().any(|&b| b != 0xff) && data[0] != 0xff
    }

    fn describe_profile_button(b: &[u8]) -> String {
        match b {
            [0x80, 0x01, hi, lo] => {
                let flags = be16(*hi, *lo);
                format!("mouse flags=0x{flags:04x}")
            }
            [0x80, 0x02, modifier, key] => format!("keyboard mod=0x{modifier:02x} key=0x{key:02x}"),
            [0x80, 0x03, hi, lo] => {
                let code = be16(*hi, *lo);
                format!("consumer=0x{code:04x}")
            }
            [0x90, special, _, profile] => format!("special=0x{special:02x} profile={profile}"),
            [0xff, ..] => "disabled".into(),
            [0x00, page, zero, offset] => format!("macro page={page} zero={zero} offset={offset}"),
            _ => "unknown".into(),
        }
    }
}
