use super::*;

/// The editor shows its own edits as it makes them, so each frame drawn for an answer to one
/// would be the last one again.
#[test]
fn an_edit_answered_as_it_was_made_asks_for_no_frame() {
    let fixture = Fixture::new();
    let hears = |text: &str, mine: bool| {
        let edit = Checklist::set_text(fixture.first, text);
        fixture.host.receive_from_replica(
            None,
            crate::ToEditor::Operations(vec![arrived(
                ChecklistContent::encode_operation(&edit),
                mine,
            )]),
        )
    };
    let makes = |text: &str| {
        let edit = Checklist::set_text(fixture.first, text);
        fixture.projection.operate(edit);
    };

    makes("whole milk");
    let flag = fixture.host.change_flag();
    flag.set(false);
    assert!(!hears("whole milk", true), "it shows already");
    assert!(
        !flag.get(),
        "a frame drawn for something else has nothing to read"
    );
    assert_eq!(fixture.projection.0.mirror.borrow().pending(), 0);

    assert!(hears("oat milk", false), "another's edit is shown");
    fixture.projection.pump();
    assert_eq!(fixture.text(fixture.first), "oat milk");

    makes("soy milk");
    fixture.reset();
    assert!(hears("rice milk", true), "the replica took it otherwise");
    fixture.projection.pump();
    assert_eq!(fixture.text(fixture.first), "rice milk");
    assert_eq!(fixture.runs()[0], 1);
}
