use super::*;

/// What a content describes itself as takes reading all of it, which the editor shown it does not
/// wait for: the host is told a step later. An edit's operation does not hold it up.
#[test]
fn an_editor_is_shown_the_content_before_the_host_is_told_what_describes_it() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    let mut replacement = ChecklistContent::default();
    let (item, created) = Checklist::add("after");
    replacement.apply(&created);
    sim.devices[0].described = None;
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    assert_eq!(texts(sim.mirror(0, 1)), ["after"]);
    let expected = crate::describe(&replacement, Uuid::nil()).derived;
    let described = sim.devices[0].described.take();
    assert_eq!(described.map(|told| told.derived), Some(expected));
    assert!(sim.devices[0].described_at > sim.devices[0].shown_at);

    let shown = sim.devices[0].shown_at;
    sim.operate(0, 1, Checklist::set_text(item, "renamed"));
    sim.settle();
    assert!(sim.devices[0].described.is_some());
    assert_eq!(
        sim.devices[0].shown_at, shown,
        "an edit is told as an operation"
    );
}
