use super::*;

#[test]
fn parses_hid_id() {
    let ue = "HID_NAME=Logitech USB Receiver\nHID_ID=0003:0000046D:0000C539\n";
    assert_eq!(parse_hid_id(ue), Some((0x046D, 0xC539)));
    assert_eq!(parse_hid_name(ue), "Logitech USB Receiver");
}

#[test]
fn finds_usage_page() {
    // 06 00 FF = Usage Page 0xFF00, then 09 01 = Usage.
    let desc = [0x06, 0x00, 0xFF, 0x09, 0x01];
    assert_eq!(first_usage_page(&desc), Some(0xFF00));
}
