use super::*;

/// Each method's id is its interface's id from the lockfile above sixteen bits of its own, as
/// the interface's entry numbers it: `shelf` is interface 1, and its methods 1 to 6, numbered in the order they were added.
#[test]
fn each_method_is_numbered_by_the_lockfile() {
    let ids: Vec<(u32, &str)> = shelf::METHODS.to_vec();
    assert_eq!(
        ids,
        vec![
            (1 << 16 | 1, "be3:interface-test/shelf#cover"),
            (1 << 16 | 2, "be3:interface-test/shelf#unlock"),
            (1 << 16 | 3, "be3:interface-test/shelf#pages"),
            (1 << 16 | 6, "be3:interface-test/shelf#shelve"),
            (1 << 16 | 4, "be3:interface-test/shelf#book.new"),
            (1 << 16 | 5, "be3:interface-test/shelf#book.read"),
        ]
    );
    assert_eq!(shelf::method_name(1 << 16 | 5), Some("be3:interface-test/shelf#book.read"));
}
