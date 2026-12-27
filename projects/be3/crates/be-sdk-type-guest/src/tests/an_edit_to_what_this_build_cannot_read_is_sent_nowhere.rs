use super::*;

/// An edit to an object that holds what this build does not read changes nothing, so it is not
/// submitted: whoever made it would send it again for ever, as the content never shows it.
#[test]
fn an_edit_to_what_this_build_cannot_read_is_sent_nowhere() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    let (item, added) = Checklist::add("kept");
    sim.operate(0, 1, added);
    sim.operate(
        0,
        1,
        ModelChange::Set {
            object: item,
            field: 1,
            value: be_wasm_schema::encode(&"half".to_owned()).unwrap().into(),
        }
        .into(),
    );
    sim.settle();
    let submitted =
        |sim: &Sim<ChecklistContent>| sim.journal.as_ref().expect("a journal").entries.len();
    let before = submitted(&sim);

    sim.operate(0, 1, Checklist::set_text(item, "refused"));
    sim.settle();
    assert_eq!(submitted(&sim), before);
    sim.operate(0, 1, add("another"));
    sim.settle();
    assert_eq!(submitted(&sim), before + 1);
}
