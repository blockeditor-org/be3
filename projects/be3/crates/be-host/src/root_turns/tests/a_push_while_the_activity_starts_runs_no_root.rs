use super::*;

#[test]
fn a_push_while_the_activity_starts_runs_no_root() {
    let turns = RootTurns::new();
    turns.open_activity();
    assert!(!turns.ask("a push"));
    turns.settle(Duration::MAX);
    assert_eq!(turns.take(), ["a push"], "the activity's root has it");
}
