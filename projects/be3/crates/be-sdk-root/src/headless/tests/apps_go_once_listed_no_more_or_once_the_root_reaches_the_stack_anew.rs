use super::*;

/// The app of an editor the stack lists no more is let go of, which stops it; reaching the
/// stack anew (`reset`, as `hear_through` does for each new reach) lets go of every app, and the
/// list heard then spawns its own.
#[test]
fn apps_go_once_listed_no_more_or_once_the_root_reaches_the_stack_anew() {
    let mut stubs = Stubs::default();
    let mut headless = Headless::default();
    headless.hear(vec![editor(1), editor(2)]);
    headless.reconcile(&mut stubs, Duration::ZERO);

    headless.hear(vec![editor(2)]);
    assert_eq!(headless.reconcile(&mut stubs, Duration::ZERO).len(), 1);
    assert!(!stubs.runs(1), "the one listed no more is let go of");
    assert!(stubs.runs(2));
    assert!(stubs.told.is_empty(), "with no failure told");

    headless.reset();
    assert!(headless.apps().is_empty());
    assert!(
        !stubs.runs(2),
        "reaching the stack anew lets go of every app"
    );
    headless.hear(vec![editor(3)]);
    headless.reconcile(&mut stubs, Duration::ZERO);
    assert!(stubs.runs(3));
    assert_eq!(stubs.spawned.len(), 3);
}
