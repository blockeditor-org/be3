use super::*;

/// A head written beside the session is merged as a peer replaces the content. Numbered before
/// the merge landed, the replacement is what the head is merged with: the merge that lacks it is
/// refused and made again. Numbered after, it replaces the merge too, which history keeps.
#[test]
fn a_replacement_after_a_merge_wins_outright_and_one_before_it_is_merged() {
    for before in [true, false] {
        let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
        for device in 0..2 {
            sim.open(device);
            sim.attach(device, 1, true);
        }
        sim.operate(0, 1, add("sealed"));
        sim.advance(crate::QUIET_INTERVAL);

        let mut elsewhere = sim.head_content();
        elsewhere.apply(&add("elsewhere"));
        sim.stalled = before;
        sim.publish_elsewhere(&elsewhere);
        let mut replacement = ChecklistContent::default();
        replacement.apply(&add("replacement"));
        sim.send_from_editor(1, 1, FromEditor::Replace(replacement.encode()));
        sim.settle();
        sim.unstall();
        for _ in 0..3 {
            sim.advance(crate::QUIET_INTERVAL);
        }

        let mut expected = vec!["replacement"];
        if before {
            assert_eq!(sim.rejections, 1, "the merge without the replacement");
            expected.push("elsewhere");
        }
        let sorted = |content: &ChecklistContent| {
            let mut texts = texts(content);
            texts.sort_by_key(|text| text != "replacement");
            texts
        };
        assert_eq!(sorted(&sim.head_content()), expected, "before: {before}");
        for device in 0..2 {
            assert_eq!(sorted(&sim.content(device)), expected, "{device}");
            assert_eq!(sorted(sim.mirror(device, 1)), expected, "{device}");
        }
        assert!(sim.kept(|content| texts(content).contains(&"elsewhere".to_owned())));
        sim.operate(1, 1, add("afterwards"));
        sim.settle();
        sim.advance(crate::QUIET_INTERVAL);
        assert_eq!(texts(&sim.head_content()).len(), expected.len() + 1);
        assert_eq!(texts(&sim.head_content()), texts(&sim.content(0)));
    }
}
