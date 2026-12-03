use super::*;

/// An app whose open was refused, or that stopped after it ran, is let go of (so the stack is
/// told to let go of its editors, as its `Embedded` drops) and its failure told to the stack,
/// which stops wanting it; while the stack still lists it, it is not spawned again, and once
/// the stack lists it no more and then again, it is.
#[test]
fn an_app_that_fails_is_let_go_of_told_and_not_spawned_again_while_listed() {
    let mut stubs = Stubs::default();
    let mut headless = Headless::default();
    headless.hear(vec![editor(1), editor(2)]);
    assert_eq!(headless.reconcile(&mut stubs, Duration::ZERO).len(), 2);
    assert!(stubs.runs(1) && stubs.runs(2));

    // The first's open is refused; the second stops after it ran.
    *stubs.spawned[0].failure.borrow_mut() = Some("refused".to_owned());
    *stubs.spawned[1].failure.borrow_mut() = Some("it crashed".to_owned());
    assert!(headless.reconcile(&mut stubs, Duration::ZERO).is_empty());
    assert!(!stubs.runs(1) && !stubs.runs(2), "both are let go of");
    assert_eq!(
        stubs.told,
        [(1, "refused".to_owned()), (2, "it crashed".to_owned())]
    );

    // Still listed, as the stack has yet to hear: neither is spawned again.
    for _ in 0..3 {
        assert!(headless.reconcile(&mut stubs, Duration::ZERO).is_empty());
    }
    assert_eq!(stubs.spawned.len(), 2, "no app is spawned again");
    assert_eq!(stubs.told.len(), 2, "nor told again");

    // Listed no more, then again: a new start.
    headless.hear(Vec::new());
    headless.reconcile(&mut stubs, Duration::ZERO);
    headless.hear(vec![editor(1)]);
    assert_eq!(headless.reconcile(&mut stubs, Duration::ZERO).len(), 1);
    assert_eq!(stubs.spawned.len(), 3);
    assert!(stubs.runs(1));
}
