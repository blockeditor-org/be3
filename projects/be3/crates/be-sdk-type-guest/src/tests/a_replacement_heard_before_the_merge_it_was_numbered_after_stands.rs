use super::*;

/// A peer replaces the content after the holder merged a head in, and a replica hears of the
/// merge last. What the merge's seal holds is older than the replacement: the replica keeps the
/// replacement, as the others do, rather than the merge with what it applied since on top.
#[test]
fn a_replacement_heard_before_the_merge_it_was_numbered_after_stands() {
    let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.operate(0, 1, add("sealed"));
    sim.advance(crate::QUIET_INTERVAL);

    sim.late_seals = Some(Vec::new());
    let mut elsewhere = sim.head_content();
    elsewhere.apply(&add("elsewhere"));
    sim.publish_elsewhere(&elsewhere);
    sim.settle();
    assert_eq!(texts(&sim.content(0)), ["sealed", "elsewhere"], "merged");
    let mut replacement = ChecklistContent::default();
    replacement.apply(&add("replacement"));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    let sealed = sim.late_seals.as_mut().expect("held back");
    // Only the merge: the replacement's own seal, still on its way, would put it right.
    sealed.retain(|(to, _, _, through, ..)| *to == 1 && *through == 1);
    assert_eq!(sealed.len(), 1, "the merge's seal");
    sim.tell_late_seals();
    for device in 0..2 {
        assert_eq!(texts(&sim.content(device)), ["replacement"], "{device}");
    }
    sim.operate(1, 1, add("afterwards"));
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(texts(&sim.head_content()), ["replacement", "afterwards"]);
}
