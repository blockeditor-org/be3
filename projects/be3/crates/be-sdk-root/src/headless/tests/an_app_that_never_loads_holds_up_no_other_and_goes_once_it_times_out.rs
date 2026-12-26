use super::*;

/// An app that never says hello holds up no other: each frame reconciles afresh, the others
/// framed meanwhile, and once its load times out (`Embedded::frame` marks it failed) it is let
/// go of and told to the stack, while the others run on.
#[test]
fn an_app_that_never_loads_holds_up_no_other_and_goes_once_it_times_out() {
    let mut stubs = Stubs::default();
    let mut headless = Headless::default();
    headless.hear(vec![editor(1), editor(2)]);
    for frame in 0..5 {
        let framed = headless.reconcile(&mut stubs, Duration::from_millis(frame));
        let keys: Vec<u64> = framed.iter().map(|app| app.key).collect();
        assert_eq!(
            keys,
            [1, 2],
            "both are framed each frame, the first stalled or not"
        );
    }
    assert_eq!(stubs.spawned.len(), 2, "spawned once each");

    // The first never loaded: its load timed out.
    *stubs.spawned[0].failure.borrow_mut() = Some("its module did not load".to_owned());
    let framed = headless.reconcile(&mut stubs, Duration::from_secs(60));
    assert_eq!(framed.iter().map(|app| app.key).collect::<Vec<_>>(), [2]);
    assert!(!stubs.runs(1) && stubs.runs(2));
    assert_eq!(stubs.told, [(1, "its module did not load".to_owned())]);
}
