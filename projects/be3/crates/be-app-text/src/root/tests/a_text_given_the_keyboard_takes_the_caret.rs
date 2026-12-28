use super::*;

#[test]
fn a_text_given_the_keyboard_takes_the_caret() {
    let mut empty = editor("");
    empty.type_text("Hi");
    assert_eq!(
        text(&empty),
        "Hi",
        "keys typed right after an empty text took the keyboard reach the text"
    );

    let mut kept = editor("Kept");
    kept.type_text("x");
    assert_eq!(
        text(&kept),
        "xKept",
        "and those typed after one with words in it did, at its start as it was never in it"
    );

    let mut locked = editor("Kept");
    locked.blur();
    locked.host().set_editable(false);
    locked.run();
    locked.focus();
    locked.type_text("x");
    assert_eq!(text(&locked), "Kept", "to be read only");
    locked.host().set_editable(true);
    locked.run();
    locked.type_text("x");
    assert_eq!(
        text(&locked),
        "xKept",
        "and has its caret once it may be edited"
    );
}
