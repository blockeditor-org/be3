use super::*;

/// Two devices that both rewrote a branch's working change in one checkout, apart: one stays at
/// the branch and the other beside it, by a name no branch may have.
#[test]
fn a_change_two_devices_rewrote_is_kept_twice() {
    let base = holding(MAIN_BRANCH, &[(MAIN_BRANCH, "base"), ("a", "base")]);
    let ours = holding(MAIN_BRANCH, &[(MAIN_BRANCH, "ours"), ("a", "ours")]);
    let theirs = holding(MAIN_BRANCH, &[(MAIN_BRANCH, "theirs"), ("a", "base")]);
    let state = merged([&base, &ours, &theirs]);
    let beside = apart(MAIN_BRANCH, change("theirs"));
    assert!(is_apart(&beside) && !is_apart(MAIN_BRANCH) && !is_apart("main (old)"));
    let mut kept = ours.clone();
    kept.set_change(&beside, Some(change("theirs")));
    assert_eq!(state, kept);
}
