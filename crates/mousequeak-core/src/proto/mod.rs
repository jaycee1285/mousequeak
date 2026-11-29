//! Protocol port. M1 implements the read path (cmd 0x06 block) for 8k_nordic;
//! other variants are detected and reported Unsupported until hardware-verified.

pub mod block;
pub mod buttons;
pub mod dpi;
pub mod g305;
pub mod info;
pub mod macros;
pub mod polling;
pub mod profile;
pub mod sensor;
pub mod system;

use crate::hid::enumerate::USAGE_PAGE_VENDOR;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    EightKNordic,
    Unsupported,
}

/// Runtime detection for the currently supported Logitech HID++ endpoint.
pub fn detect(usage_page: u16) -> Variant {
    if usage_page == USAGE_PAGE_VENDOR {
        Variant::EightKNordic
    } else {
        Variant::Unsupported
    }
}
