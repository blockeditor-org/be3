use std::sync::Arc;

use beui_text_editor_core::{Core, EditorCommand, UDDirection};

use super::*;

#[test]
fn what_someone_types_at_the_texts_end_as_that_line_moves_is_kept_once() {
    for typed_first in [false, true] {
        let mut content = note("one\ntwo\nthree");
        let (mover, typer) = (Arc::new(live(&content)), live(&content));
        let mut core = Core::new(mover.clone());
        let end = core.position(usize::MAX);
        core.execute_command(EditorCommand::SetSelection {
            anchor: end,
            focus: end,
        });
        core.execute_command(EditorCommand::MoveLines(UDDirection::Up));
        typer.edit(Vec::new(), &mut |edit| edit.replace(13, 0, b"!"));
        let (first, second) = match typed_first {
            true => (&typer, &*mover),
            false => (&*mover, &typer),
        };
        send(first, &mut content);
        send(second, &mut content);
        mover.adopt(&content);
        typer.adopt(&content);
        assert_eq!(mover.bytes(), typer.bytes());
        // On which line may differ, by who was first.
        let words = String::from_utf8(mover.bytes().to_vec()).expect("it is text");
        assert_eq!(words.replacen('!', "", 1), "one\nthree\ntwo");
    }
}
