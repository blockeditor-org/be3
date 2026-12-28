use super::*;
use crate::reactive::IntoProp;

#[test]
fn a_props_memo_is_the_memo_it_was_passed_or_a_constant() {
    let _root = ::beui_reactive::RootScope::new();
    let count = create_signal(1);
    let doubled = create_memo(move || count.get() * 2);
    let passed: Prop<i32> = doubled.into_prop();
    assert_eq!(passed.memo(), doubled);

    let fixed = Prop::Static(3).memo();
    assert_eq!(fixed.get_untracked(), 3);
    let reads = create_binding(move || fixed.track());
    assert!(reads.is_disposed(), "it never changes");

    let computed = Prop::dynamic(move || count.get() + 1).memo();
    count.set(4);
    assert_eq!(computed.get_untracked(), 5);
}
