use super::*;

/// A whole state edited by hand, sent as what differs from the state it was made on
/// (`FromEditor::EditToward`), lands as the type's own operations: the content takes the
/// change, and one undo takes it back.
#[test]
fn an_edit_toward_a_state_edited_by_hand_lands_and_undoes_as_one_step() {
    let (mut sim, a, _) = super::tentative::dragging(1);
    let base = sim.content(0);
    let mut wanted = base.clone();
    be_block_content::LiveEdit::apply(&mut wanted, &Checklist::set_text(a, "by hand"));

    sim.send_from_editor(
        0,
        2,
        FromEditor::EditToward {
            id: 1,
            base: base.encode(),
            wanted: wanted.encode(),
        },
    );
    sim.settle();
    assert_eq!(texts(&sim.content(0)), ["by hand", "b"]);
    assert!(sim.devices[0].undo.can_undo);

    assert!(sim.change(0, Change::Undo));
    sim.settle();
    assert_eq!(texts(&sim.content(0)), ["a", "b"], "one undo takes the hand edit back");
}
