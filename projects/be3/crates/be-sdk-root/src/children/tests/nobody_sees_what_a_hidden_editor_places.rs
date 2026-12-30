use super::*;

#[test]
fn nobody_sees_what_a_hidden_editor_places() {
    let card = placed(rect((0.0, 0.0), (200.0, 100.0)), ChildMode::Live);
    let canvas = EditorShown {
        hidden: true,
        ..EditorShown::default()
    };
    let text = shown_within(canvas, Some(&card));
    assert!(text.hidden, "a text on a canvas in a hidden tab");
    assert!(shown_within(text, Some(&card)).hidden, "a picture in it");
    assert!(!shown_within(EditorShown::default(), Some(&card)).hidden);
}
