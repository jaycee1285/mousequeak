use super::*;
use mousequeak_core::proto::block;
use mousequeak_core::proto::buttons::ButtonInfo;
use std::sync::mpsc::{Receiver, channel};

fn app() -> App {
    let (tx, _rx) = channel();
    App::new(tx)
}

fn sample_buttons() -> Vec<ButtonInfo> {
    (0..16u8)
        .map(|id| {
            let (type_id, data) = match id {
                5 | 10 => (3, 0xe900ff),
                6 | 11 => (3, 0xea00ff),
                12 | 15 => (0, 0),
                _ => (0, 0xffffff),
            };
            ButtonInfo { id, type_id, data, display_type: "Default".into(), label: "x".into() }
        })
        .collect()
}

/// App with a connected device + populated snapshot; returns the Cmd receiver.
fn connected() -> (App, Receiver<Cmd>) {
    let (tx, rx) = channel();
    let mut a = App::new(tx);
    a.apply(Update::Connected {
        name: "Logitech G305 Ultra-Link 8K".into(),
        variant: Variant::EightKNordic,
        firmware: "0.1.6".into(),
        transport: "2.4 GHz",
    });
    a.apply(Update::Settings(Box::new(block::sample_settings())));
    a.apply(Update::Buttons(sample_buttons()));
    while rx.try_recv().is_ok() {} // drain any lazy-load requests
    (a, rx)
}

#[test]
fn vertical_navigates_sections_when_sidebar_focused() {
    let mut a = app();
    assert_eq!(a.screen_idx, 0);
    a.update(Action::Vertical(1));
    assert_eq!(a.screen_idx, 1);
    a.update(Action::Vertical(-1));
    assert_eq!(a.screen_idx, 0);
    a.update(Action::Vertical(-1)); // wraps to last
    assert_eq!(a.screen_idx, Screen::ALL.len() - 1);
}

#[test]
fn enter_focuses_content_only_on_interactive_screen() {
    let mut a = app();
    a.update(Action::Enter); // Overview not interactive
    assert_eq!(a.focus, Focus::Sidebar);
    a.update(Action::Vertical(1));
    assert_eq!(a.screen(), Screen::Dpi);
    a.update(Action::Enter);
    assert_eq!(a.focus, Focus::Content);
}

#[test]
fn vertical_moves_cursor_when_content_focused() {
    let mut a = app();
    a.update(Action::Vertical(1)); // -> DPI
    a.update(Action::Enter); // focus content
    let section = a.screen_idx;
    a.update(Action::Vertical(1));
    assert_eq!(a.screen_idx, section, "section must not change in content focus");
    assert_eq!(a.dpi_cursor, 0, "DPI is a single current-value control");
    a.update(Action::Back);
    assert_eq!(a.focus, Focus::Sidebar);
}

#[test]
fn theme_picker_previews_and_reverts() {
    let (mut a, _rx) = connected();
    assert_eq!(a.theme_idx, 0);
    a.update(Action::CycleTheme); // open picker (saves 0)
    assert!(matches!(a.modal, Some(Modal::ThemePicker)));
    a.update(Action::Vertical(1)); // live preview -> Gruvbox
    assert_eq!(a.theme_idx, 1);
    a.update(Action::Back); // revert + close
    assert_eq!(a.theme_idx, 0);
    assert!(a.modal.is_none());
    // confirm path keeps the previewed theme
    a.update(Action::CycleTheme);
    a.update(Action::Vertical(2));
    a.update(Action::Enter);
    assert_eq!(a.theme_idx, 2);
    assert!(a.modal.is_none());
}

#[test]
fn dpi_enter_opens_input_and_applies() {
    let (mut a, rx) = connected();
    a.update(Action::Vertical(1)); // DPI
    a.update(Action::Enter); // focus content
    a.update(Action::Enter); // open numeric input
    assert!(matches!(a.modal, Some(Modal::DpiInput)));
    for c in "1200".chars() {
        a.input_char(c);
    }
    a.input_commit();
    match rx.try_recv().unwrap() {
        Cmd::SetDpi { index, value } => {
            assert_eq!(index, 0);
            assert_eq!(value, 1200);
        }
        other => panic!("expected SetDpi, got {other:?}"),
    }
    assert!(a.modal.is_none());
}

#[test]
fn sensor_toggle_marks_diff_and_confirm_applies() {
    let (mut a, rx) = connected();
    for _ in 0..3 {
        a.update(Action::Vertical(1)); // -> Sensor
    }
    assert_eq!(a.screen(), Screen::Sensor);
    a.update(Action::Enter); // content
    a.update(Action::Vertical(1));
    a.update(Action::Vertical(1)); // cursor -> Motion sync
    assert!(a.sensor_diff().is_empty());
    a.update(Action::Toggle); // flip motion
    assert!(!a.sensor_diff().is_empty());
    a.update(Action::Enter); // diff confirm modal
    assert!(matches!(a.modal, Some(Modal::ConfirmSensor)));
    a.update(Action::Enter); // confirm -> apply
    assert!(matches!(rx.try_recv().unwrap(), Cmd::SetSensor(_)));
    assert!(a.modal.is_none());
}

#[test]
fn onboard_bindings_stay_read_only_even_with_left_lock_off() {
    let (mut a, _rx) = connected();
    for _ in 0..4 {
        a.update(Action::Vertical(1)); // -> Buttons
    }
    a.update(Action::Enter);
    a.button_cursor = 3; // after three Host rows: onboard button 0 (Left)
    assert!(a.left_lock);
    a.update(Action::Enter); // picker blocked while locked
    assert!(a.modal.is_none());
    a.update(Action::ToggleLock);
    a.update(Action::Enter);
    assert!(a.modal.is_none());
    assert!(a.status.text.contains("read-only"));
}

#[test]
fn button_picker_disable_sends_cmd() {
    let (mut a, rx) = connected();
    for _ in 0..4 {
        a.update(Action::Vertical(1)); // -> Buttons
    }
    assert_eq!(a.screen(), Screen::Buttons);
    a.update(Action::Enter); // content
    a.update(Action::Enter); // open picker on host Middle
    assert!(matches!(a.modal, Some(Modal::ButtonPicker(_))));
    a.update(Action::Vertical(1));
    a.update(Action::Vertical(1)); // type list: Mouse, Media, -> Disable
    while rx.try_recv().is_ok() {}
    a.update(Action::Enter); // commit Disable
    match rx.try_recv().unwrap() {
        Cmd::SetButtonDisable(id) => assert_eq!(id, remap::HOST_IDS[0]),
        other => panic!("expected SetButtonDisable, got {other:?}"),
    }
    assert!(a.modal.is_none());
}

#[test]
fn host_remapping_can_be_configured_without_hid_connection() {
    let (tx, rx) = channel();
    let mut a = App::new(tx);
    a.screen_idx = 4;
    a.update(Action::Enter);
    a.button_cursor = 1; // Back
    a.update(Action::SetDisable);
    assert!(matches!(rx.try_recv().unwrap(), Cmd::SetButtonDisable(129)));
    a.update(Action::SetDefault);
    assert!(matches!(rx.try_recv().unwrap(), Cmd::SetButtonDefault(129)));
    a.update(Action::Enter);
    a.update(Action::Enter); // Mouse values
    a.update(Action::Vertical(3)); // forward
    a.update(Action::Enter);
    assert!(matches!(rx.try_recv().unwrap(), Cmd::SetButtonMouse { id: 129, action } if action == "forward"));
}

#[test]
fn refresh_keeps_active_host_assignments_and_reports_pending_ones() {
    let (mut a, _) = connected();
    let mut state = RemapState::default();
    state.bindings[1] = remap::Binding::Mouse("forward");
    state.status = "waiting for G305".into();
    a.apply(Update::Remap(state.clone()));
    assert!(a.buttons[1].label.contains("pending"));
    state.active = true;
    state.status = "Active".into();
    a.apply(Update::Remap(state));
    a.apply(Update::Buttons(sample_buttons()));
    assert_eq!(a.buttons[1].label, "Back -> forward");
    assert_eq!(a.remap.status, "Active");
    assert_eq!(a.buttons.len(), 19);
}

#[test]
fn firmware_check_compares_versions() {
    let (mut a, _rx) = connected();
    a.apply(Update::Firmware { latest: Some("0.1.6".into()) });
    assert!(matches!(a.fw_check, FwCheck::UpToDate));
    a.apply(Update::Firmware { latest: Some("0.1.7".into()) });
    assert!(matches!(a.fw_check, FwCheck::Available(ref v) if v == "0.1.7"));
    a.apply(Update::Firmware { latest: None });
    assert!(matches!(a.fw_check, FwCheck::Failed));
}

#[test]
fn refresh_status_clears_when_data_lands() {
    let (mut a, _rx) = connected();
    a.update(Action::Refresh);
    assert_eq!(a.status.text, "refreshing…");
    a.apply(Update::Settings(Box::new(block::sample_settings())));
    assert!(a.status.text.starts_with("connected:"));
}

#[test]
fn reset_modal_confirm_sends_factory_reset() {
    let (mut a, rx) = connected();
    a.update(Action::ResetPrompt);
    assert!(matches!(a.modal, Some(Modal::ConfirmReset)));
    a.update(Action::Confirm);
    assert!(matches!(rx.try_recv().unwrap(), Cmd::FactoryReset));
    assert!(a.modal.is_none());
}
