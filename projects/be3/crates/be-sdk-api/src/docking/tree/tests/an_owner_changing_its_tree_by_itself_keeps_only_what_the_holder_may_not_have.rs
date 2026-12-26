use super::*;

#[test]
fn an_owner_changing_its_tree_by_itself_keeps_only_what_the_holder_may_not_have() {
    let mut ends = Ends::new();
    for step in 0..1_000 {
        ends.guest.open = vec![format!("panel {step}")];
        ends.declare();
        while ends.hear_up().is_some() || ends.hear_down() {}
        let kept = ends.guest.tree.sent.len() as u64;
        assert!(kept < ACKNOWLEDGED, "after {step} changes it keeps {kept}");
    }
    ends.settle();
}
