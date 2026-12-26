use super::*;

#[test]
fn a_push_during_anothers_root_runs_no_second_one_and_is_answered() {
    let turns = RootTurns::new();
    assert!(turns.ask(1));
    let mut answered = Vec::new();
    turns.run(|asked| {
        if asked == [1] {
            assert!(!turns.ask(2), "a root runs");
            answered.extend(turns.take());
            assert!(!turns.ask(3), "one that ends still runs");
        }
        answered.extend(asked);
        Vec::new()
    });
    assert_eq!(answered, [2, 1, 3]);
    assert!(turns.ask(4), "none runs any more");
}
