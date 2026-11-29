use super::*;

#[test]
#[ignore = "reads the connected G305 input capabilities; never grabs or writes input"]
fn live_read_g305_input_capabilities() {
    let node = input_node().unwrap();
    let device = Device::open(&node).unwrap();
    let id = device.input_id();
    assert_eq!(id.vendor(), VID);
    assert!(KNOWN_PIDS.contains(&id.product()));
    for key in SOURCE_KEYS {
        assert!(device.supported_keys().unwrap().contains(key));
    }
    for axis in [Axis::REL_X, Axis::REL_Y] {
        assert!(device.supported_relative_axes().unwrap().contains(axis));
    }
    eprintln!(
        "{}: {} {:04x}:{:04x}; Middle/Back/Forward and X/Y present",
        node.display(),
        device.name().unwrap_or("?"),
        id.vendor(),
        id.product()
    );
}

fn edges(events: Vec<InputEvent>) -> Vec<(u16, u16, i32)> {
    events
        .into_iter()
        .map(|e| (e.event_type().0, e.code(), e.value()))
        .collect()
}

#[test]
fn changing_a_held_mapping_releases_the_original_output() {
    let mut router = Router::default();
    let mut bindings = [
        Binding::Default,
        Binding::Mouse("forward"),
        Binding::Default,
    ];
    assert_eq!(
        edges(router.key(Key::BTN_SIDE.0, 1, &bindings)),
        vec![(1, Key::BTN_EXTRA.0, 1)]
    );
    bindings[1] = Binding::Media("Mute");
    assert_eq!(
        edges(router.key(Key::BTN_SIDE.0, 0, &bindings)),
        vec![(1, Key::BTN_EXTRA.0, 0)]
    );
    assert!(router.held.is_empty());
    assert_eq!(
        edges(router.key(Key::BTN_SIDE.0, 1, &bindings)),
        vec![(1, Key::KEY_MUTE.0, 1)]
    );
}

#[test]
fn physical_click_and_remapped_click_share_one_output_hold() {
    let mut router = Router::default();
    let bindings = [Binding::Mouse("left"), Binding::Default, Binding::Default];
    assert_eq!(
        edges(router.key(Key::BTN_LEFT.0, 1, &bindings)),
        vec![(1, Key::BTN_LEFT.0, 1)]
    );
    assert!(router.key(Key::BTN_MIDDLE.0, 1, &bindings).is_empty());
    assert!(router.key(Key::BTN_LEFT.0, 0, &bindings).is_empty());
    assert_eq!(
        edges(router.key(Key::BTN_MIDDLE.0, 0, &bindings)),
        vec![(1, Key::BTN_LEFT.0, 0)]
    );
}

#[test]
fn disable_and_repeat_do_not_leak_source_clicks() {
    let mut router = Router::default();
    let bindings = [
        Binding::Default,
        Binding::Disable,
        Binding::Media("Play/Pause"),
    ];
    for value in [1, 2, 1, 0] {
        assert!(router.key(Key::BTN_SIDE.0, value, &bindings).is_empty());
    }
    assert_eq!(
        edges(router.key(Key::BTN_EXTRA.0, 1, &bindings)),
        vec![(1, Key::KEY_PLAYPAUSE.0, 1)]
    );
    assert!(router.key(Key::BTN_EXTRA.0, 2, &bindings).is_empty());
    assert!(router.key(Key::BTN_EXTRA.0, 1, &bindings).is_empty());
    assert_eq!(
        edges(router.key(Key::BTN_EXTRA.0, 0, &bindings)),
        vec![(1, Key::KEY_PLAYPAUSE.0, 0)]
    );
}

#[test]
fn wheel_mapping_fires_once_and_double_click_has_separate_frames() {
    let mut router = Router::default();
    let bindings = [
        Binding::Mouse("leftDouble"),
        Binding::Mouse("downScroll"),
        Binding::Default,
    ];
    assert_eq!(
        edges(router.key(Key::BTN_SIDE.0, 1, &bindings)),
        vec![(2, Axis::REL_WHEEL.0, -1)]
    );
    assert!(router.key(Key::BTN_SIDE.0, 0, &bindings).is_empty());
    assert_eq!(
        edges(router.key(Key::BTN_MIDDLE.0, 1, &bindings)),
        vec![
            (1, Key::BTN_LEFT.0, 1),
            (0, 0, 0),
            (1, Key::BTN_LEFT.0, 0),
            (0, 0, 0),
            (1, Key::BTN_LEFT.0, 1),
            (0, 0, 0),
            (1, Key::BTN_LEFT.0, 0),
            (0, 0, 0),
        ]
    );
}

#[test]
fn shutdown_releases_every_output_once_and_does_not_leak_held_keys() {
    let mut router = Router::default();
    let bindings = [
        Binding::Mouse("left"),
        Binding::Mouse("left"),
        Binding::Media("Mute"),
    ];
    for key in [
        Key::BTN_LEFT,
        Key::BTN_MIDDLE,
        Key::BTN_SIDE,
        Key::BTN_EXTRA,
    ] {
        router.key(key.0, 1, &bindings);
    }
    let mut releases = edges(router.release_all());
    releases.sort();
    let mut expected = vec![(1, Key::BTN_LEFT.0, 0), (1, Key::KEY_MUTE.0, 0)];
    expected.sort();
    assert_eq!(releases, expected);
    assert!(router.release_all().is_empty());
    assert!(router.down.is_empty());
}

#[test]
fn every_picker_action_is_supported_and_left_right_dpi_are_not_sources() {
    for (action, _) in MOUSE_ACTIONS {
        let binding = Binding::mouse(action).unwrap();
        assert!(
            output_key(&binding, Key::BTN_SIDE).is_some()
                || [
                    "leftDouble",
                    "upScroll",
                    "downScroll",
                    "leftScroll",
                    "rightScroll"
                ]
                .contains(&action)
        );
    }
    for (action, _) in MEDIA_ACTIONS {
        assert!(output_key(&Binding::media(action).unwrap(), Key::BTN_SIDE).is_some());
    }
    assert!(Binding::mouse("bogus").is_err());
    for id in 0..128 {
        assert!(host_index(id).is_none());
    }
    let mut router = Router::default();
    let bindings = [Binding::Disable, Binding::Disable, Binding::Disable];
    for key in [Key::BTN_LEFT, Key::BTN_RIGHT] {
        assert_eq!(edges(router.key(key.0, 1, &bindings)), vec![(1, key.0, 1)]);
        assert_eq!(edges(router.key(key.0, 0, &bindings)), vec![(1, key.0, 0)]);
    }
}
