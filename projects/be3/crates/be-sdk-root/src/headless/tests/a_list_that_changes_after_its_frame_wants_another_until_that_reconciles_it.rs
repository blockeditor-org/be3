use super::*;

/// What the stack lists and which app fails is heard at any time, and taken in only as a frame of
/// the root's begins: heard while that frame still waits for others, it wants the next.
#[test]
fn a_list_that_changes_after_its_frame_wants_another_until_that_reconciles_it() {
    let mut stubs = Stubs::default();
    let mut headless = Headless::default();
    let frame = |headless: &mut Headless<App>, stubs: &mut Stubs| {
        headless.reconcile(stubs, Duration::ZERO);
        assert!(!headless.unsettled(stubs), "a frame leaves nothing to do");
    };
    frame(&mut headless, &mut stubs);

    headless.hear(vec![editor(1), editor(2)]);
    assert!(headless.unsettled(&stubs), "two are to be spawned");
    frame(&mut headless, &mut stubs);

    *stubs.spawned[0].failure.borrow_mut() = Some("refused".to_owned());
    assert!(
        headless.unsettled(&stubs),
        "one is to be let go of and told"
    );
    frame(&mut headless, &mut stubs);

    headless.hear(vec![editor(1)]);
    assert!(headless.unsettled(&stubs), "one is listed no more");
    frame(&mut headless, &mut stubs);
}
