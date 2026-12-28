use super::*;
use crate::Memo;

#[test]
fn what_reads_only_constants_never_runs_again() {
    let _root = RootScope::new();
    let given = Memo::constant(2);
    let twice = create_memo(move || given.get() * 2);
    let more = create_memo(move || twice.get() + given.get());
    assert_eq!(more.get_untracked(), 6);

    let source = create_signal(1);
    let sum = create_memo(move || more.get() + source.get());
    let bound = create_binding(move || more.track());
    let mixed = create_binding(move || {
        more.track();
        sum.track();
    });
    let effect = create_effect(move || twice.track());
    flush();
    assert!(bound.is_disposed(), "a binding of a constant");
    assert!(effect.is_disposed(), "an effect of a constant");
    assert!(
        !mixed.is_disposed(),
        "one that reads a signal too, by a memo"
    );

    source.set(5);
    flush();
    assert_eq!(sum.get_untracked(), 11);
}
