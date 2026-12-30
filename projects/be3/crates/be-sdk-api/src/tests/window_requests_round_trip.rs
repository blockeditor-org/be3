use super::*;

#[test]
fn window_requests_round_trip() {
    {
        let message = LayoutCommit {
            windows: vec![ScreenWindow {
                screen: ScreenId(7),
                window: WindowRequests {
                    masked: be_lib_ui_types::Masked(true),
                    cursor: CursorIcon::Crosshair,
                    pointer_locked: true,
                    pointer_confined: true,
                    ime: None,
                    handles_back: true,
                    wants_keyboard: true,
                    intercepted_keys: vec![KeyChord {
                        key: Key::Escape,
                        modifiers: Modifiers::default(),
                        tap: true,
                    }],
                    pastes: vec!["image/png".to_owned(), "text/plain".to_owned()],
                    clipboard_keys: true,
                    keyboard_toggles: 3,
                    every_sample: true,
                    keeps_finger: true,
                    caret: true,
                    every_key: true,
                    tabbed_past: Some(be_lib_ui_types::window::TabEnd::Last),
                    unheard_keys: vec![KeyChord::new(Key::P, Modifiers::default())],
                },
            }],
            ..frame(1)
        };
        round_trips(&message);
    }
}
