use super::*;

/// The host is told what describes a replacement a step after its editor is shown it: a replica
/// closed before that step tells it as it goes, since nobody else would.
#[test]
fn closing_right_after_a_replacement_describes_it_first() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.settle();
    let mut replacement = ChecklistContent::default();
    let (_, created) = Checklist::add("after");
    replacement.apply(&created);
    sim.devices[0].described = None;
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    assert!(sim.devices[0].described.is_none());
    sim.close(0);
    let expected = crate::describe(&replacement, Uuid::nil()).derived;
    let described = sim.devices[0].described.take();
    assert_eq!(described.map(|told| told.derived), Some(expected));
    assert!(sim.devices[0].module.is_none(), "it was released");
}
