use super::*;

#[test]
fn typing_starts_in_the_cell_and_enter_or_tab_go_on() {
    let (mut harness, fields) = words(&[&["a", "b"], &["c", "d"]]);
    harness.click(cell(0, fields[0]));
    harness.type_text("new");
    harness.run();
    harness.snapshot("a_cell_typed_in");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(said(&harness), "new|b\nc|d");

    harness.type_text("x");
    harness.key(Key::Tab, Modifiers::NONE);
    harness.run();
    harness.type_text("y");
    harness.key(Key::ArrowUp, Modifiers::NONE);
    harness.run();
    assert_eq!(said(&harness), "new|b\nx|y");

    harness.key(Key::F2, Modifiers::NONE);
    harness.key(Key::End, Modifiers::NONE);
    harness.type_text("!");
    harness.key(Key::Escape, Modifiers::NONE);
    harness.run();
    assert_eq!(said(&harness), "new|b\nx|y", "escape keeps what was there");

    harness.click(cell(0, fields[0]));
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        copied_text(&mut harness),
        ["x"],
        "enter alone goes down too"
    );
    harness.key(Key::Enter, Modifiers::SHIFT);
    assert_eq!(copied_text(&mut harness), ["new"]);

    harness.double_click(cell(0, fields[1]));
    harness.key(Key::End, Modifiers::NONE);
    harness.type_text("!");
    harness.click(cell(1, fields[1]));
    harness.run();
    assert_eq!(said(&harness), "new|b!\nx|y");
    assert_eq!(
        copied_text(&mut harness),
        ["y"],
        "the cell pressed is the selected one"
    );
}
