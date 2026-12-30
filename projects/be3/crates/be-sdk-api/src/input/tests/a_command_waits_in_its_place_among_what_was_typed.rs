use super::*;
use crate::{EditorInstanceId, ViewId, ViewRef};

/// What was typed after a command never joins what was typed before it.
#[test]
fn a_command_waits_in_its_place_among_what_was_typed() {
    let typed = |text: &str| AppInput::Batch(input(Input::Text(text.to_owned())));
    let command = AppInput::RunAction {
        view: ViewRef {
            instance: EditorInstanceId(1),
            view: ViewId::MAIN,
        },
        id: "editor.undo".to_owned(),
        anchor: None,
    };
    let mut waiting = Vec::new();
    for incoming in [typed("a"), command.clone(), typed("b")] {
        AppInput::queue(&mut waiting, incoming);
    }
    assert_eq!(waiting, [typed("a"), command, typed("b")]);
}
