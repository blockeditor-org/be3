use super::*;

#[test]
fn a_tap_where_the_caret_is_opens_the_menu_and_again_closes_it() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("Hello there");
    let (start, further) = (text.at(0, 0.0), text.at(0, 40.0));

    // Its caret is there before it has the focus, which the first tap gives it.
    text.tap(start);
    assert_eq!(text.offers(), [""; 0]);
    text.tap(start);
    assert_eq!(text.offers(), ["Paste", "Select All"]);
    text.tap(start);
    assert_eq!(text.offers(), [""; 0]);

    text.tap(start);
    text.tap(further);
    assert_eq!(text.offers(), [""; 0], "a tap elsewhere moves the caret");
    let [handle] = text.handles()[..] else {
        panic!("a caret set by a finger has its handle");
    };
    text.tap(handle);
    assert_eq!(text.offers(), ["Paste", "Select All"]);
    text.tap(handle);
    assert_eq!(text.offers(), [""; 0], "the handle opens and closes it too");
}
