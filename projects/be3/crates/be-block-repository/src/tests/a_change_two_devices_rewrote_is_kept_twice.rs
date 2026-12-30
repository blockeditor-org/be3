use super::*;

/// Two devices that both rewrote a branch's working change in one checkout, apart: one stays at
/// the branch and the other is listed beside it, by a name no branch has.
#[test]
fn a_change_two_devices_rewrote_is_kept_twice() {
    let base = holding(MAIN_BRANCH, &[(MAIN_BRANCH, "base"), ("a", "base")]);
    let mut ours = holding(MAIN_BRANCH, &[(MAIN_BRANCH, "ours"), ("a", "ours")]);
    let mut theirs = holding(MAIN_BRANCH, &[(MAIN_BRANCH, "theirs"), ("a", "base")]);
    (ours.written, theirs.written) = (base.written, base.written);
    let state = merged([&base, &ours, &theirs]);
    assert_eq!(state.changes, ours.changes);
    let branches = [MAIN_BRANCH, "main-2"].map(|name| (name.to_owned(), change("version")));
    assert_eq!(
        state.twins(&branches.into()),
        [("main-3".to_owned(), change("theirs"))]
    );

    // One device made a branch, which takes the change shown along; the other rewrote that.
    let mut made = holding("new", &[("new", "base"), ("a", "base")]);
    let mut wrote = holding(MAIN_BRANCH, &[(MAIN_BRANCH, "wrote"), ("a", "base")]);
    (made.written, wrote.written) = (base.written, base.written);
    let kept = holding(
        "new",
        &[("new", "base"), (MAIN_BRANCH, "wrote"), ("a", "base")],
    );
    for sides in [[&base, &made, &wrote], [&base, &wrote, &made]] {
        let state = merged(sides);
        assert_eq!((&state.branch, state.writing), (&kept.branch, None));
        assert_eq!(state.changes, kept.changes);
        assert!(state.apart.is_empty());
    }
}
