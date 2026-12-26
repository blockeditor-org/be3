use be_sdk::TimedInput;
use beui::input::Keystroke;
use beui::styled::*;

use super::*;

/// A window left at once hands over the last keys and the loss of the keyboard together.
#[test]
fn what_is_typed_just_before_the_keyboard_goes_is_still_typed() {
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

    for letter in ["a", "b"] {
        for pressed in [true, false] {
            let key = Keystroke {
                key: None,
                pressed,
                repeat: false,
                evdev: None,
                text: pressed.then(|| letter.to_owned()),
            };
            surface.input(&main, &TimedInput::from(Input::Key(key)), None);
        }
    }
    surface.input(&main, &TimedInput::from(Input::Focus(false)), None);
    one(&mut surface, &main);
    one(&mut surface, &main);
    assert_eq!(value.get_untracked(), "ab");
}
