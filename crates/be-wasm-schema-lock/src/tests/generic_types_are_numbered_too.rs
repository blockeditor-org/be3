use super::*;

#[test]
fn generic_types_are_numbered_too() {
    let source = "#[derive(Schema)] #[schema(unfrozen)] struct Pair<T> { first: T, second: T }";
    let lock = lock_of(&[("a.rs", source)], &Lock::default()).unwrap();
    assert_eq!(
        ids(&lock, "Pair"),
        [(1, "first".into(), false), (2, "second".into(), false)]
    );
}
