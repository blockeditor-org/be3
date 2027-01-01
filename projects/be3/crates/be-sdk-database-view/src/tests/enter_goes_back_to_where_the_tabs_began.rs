use super::*;

#[test]
fn enter_goes_back_to_where_the_tabs_began() {
    let (mut harness, fields) = words(&[&["a", "b", "c"]]);
    harness.click(cell(1, fields[1]));
    harness.type_text("1");
    harness.key(Key::Tab, Modifiers::NONE);
    harness.type_text("2");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    harness.type_text("3");
    harness.key(Key::Tab, Modifiers::NONE);
    harness.run();
    harness.key(Key::Enter, Modifiers::NONE);
    harness.type_text("4");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(said(&harness), "a|b|c\n|1|2\n|3|\n|4|");

    harness.click(cell(1, fields[1]));
    harness.type_text("5");
    harness.key(Key::Tab, Modifiers::NONE);
    harness.run();
    harness.key(Key::ArrowUp, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        copied_text(&mut harness),
        ["2"],
        "the arrows begin elsewhere"
    );
}
