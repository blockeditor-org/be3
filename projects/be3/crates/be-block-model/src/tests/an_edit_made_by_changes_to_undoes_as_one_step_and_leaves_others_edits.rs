use super::*;

/// The changes `changes_to` gives are an ordinary edit: undone as one step, they put back what
/// they changed and leave alone what someone else changed meanwhile.
#[test]
fn an_edit_made_by_changes_to_undoes_as_one_step_and_leaves_others_edits() {
    let mut document = Document::new(&Everything {
        name: "before".to_owned(),
        body: Text::new("a body"),
        ..Everything::default()
    });
    let wanted = Document::new(&Everything {
        name: "after".to_owned(),
        body: Text::new("a body"),
        ..document.root()
    });
    let edit = Edit(document.changes_to(&wanted));
    let step = document.step(&edit).expect("the edit changes something");
    document.apply(&edit);
    assert_eq!(document.root().name, "after");

    document.apply(&Everything::COUNT.add(ObjectId::ROOT, 5).into());
    document.apply(&step.undo());
    assert_eq!(
        document.root().name,
        "before",
        "the undo puts back what it changed"
    );
    assert_eq!(
        document.root().count,
        Count(5),
        "and leaves another edit alone"
    );
}
