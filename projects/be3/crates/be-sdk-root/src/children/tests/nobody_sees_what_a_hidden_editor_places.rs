use super::*;

#[test]
fn nobody_sees_what_a_hidden_editor_places() {
    let canvas = EditorShown {
        hidden: true,
        ..EditorShown::default()
    };
    let text = shown_within(canvas);
    assert!(text.hidden, "a text on a canvas in a hidden tab");
    assert!(shown_within(text).hidden, "a picture in it");
    assert!(!shown_within(EditorShown::default()).hidden);
}
