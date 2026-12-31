use std::sync::Arc;

use beui_text_editor_core::{Core, EditorCommand, UDDirection};

use super::*;

#[test]
fn what_someone_types_at_the_texts_end_stays_on_its_line_as_that_moves() {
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
        assert_eq!(&*mover.bytes(), b"one\nthree\ntwo");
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
        assert_eq!(
            &*mover.bytes(),
            b"one\nthree!\ntwo",
            "typed first: {typed_first}"
        );
    }
}
