use be_sdk::TimedInput;
use beui::input::Keystroke;
use beui::styled::*;

use super::*;

/// The keyboard leaves in the same batch, and the text typed before that is still all typed.
#[test]
fn a_long_burst_of_keys_says_it_has_input_waiting_until_it_is_all_typed() {
    let _root = RootScope::new();
    let value = create_signal(String::new());
    let mut surface = launched(
        &EditorHost::default(),
        Windowed::new(move |_: ViewRef| {
            view! {
                <TextInput value />
            }
        }),
    );
    let mut main = whole(80.0, 60.0);
    main.windows = true;
    one(&mut surface, &main);
    surface.input(&main, &TimedInput::from(Input::Focus(true)), None);
    let at = pos2(20.0, 10.0);
    for pressed in [true, false] {
        surface.input(
            &main,
            &TimedInput::from(Input::PointerButton {
                pos: at,
                button: be_sdk::PointerButton::Primary,
                pressed,
            }),
            None,
        );
    }
    one(&mut surface, &main);

    let typed: String = ('a'..='z').cycle().take(100).collect();
    for letter in typed.chars() {
        for pressed in [true, false] {
            let key = Keystroke {
                key: Some(be_sdk::Key::A),
                pressed,
                repeat: false,
                evdev: None,
                text: pressed.then(|| letter.to_string()),
            };
            surface.input(&main, &TimedInput::from(Input::Key(key)), None);
        }
    }
    surface.input(&main, &TimedInput::from(Input::Focus(false)), None);

    let first = surface.frame(&[main.clone()]);
    assert!(
        first.iter().all(|frame| frame.input_waiting),
        "a frame that heard part of it says so"
    );
    let heard = value.with_untracked(String::len);
    assert!(
        (1..typed.len()).contains(&heard),
        "the first frame hears a part, not {heard}"
    );
    let second = surface.frame(&[main.clone()]);
    assert!(second.iter().all(|frame| !frame.input_waiting));
    assert_eq!(value.get_untracked(), typed);
}
