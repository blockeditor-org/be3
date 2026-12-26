use super::*;

#[test]
fn the_activity_does_not_wait_for_a_pushs_root_that_panicked() {
    let turns = RootTurns::new();
    assert!(turns.ask(()));
    std::thread::scope(|scope| {
        let ran = scope.spawn(|| turns.run(|_| panic!("the root panicked")));
        assert!(ran.join().is_err());
    });
    turns.open_activity();
}
