use super::*;

/// Each method's id is its interface's id from the repository's interfaces.lock above sixteen
/// bits of its own, as the interface's entry in its crate's lockfile numbers it: `shelf` is
/// interface 4 there, and its methods 1 to 7, numbered in the order they were added.
#[test]
fn each_method_is_numbered_by_the_lockfile() {
    let ids: Vec<(u32, &str)> = shelf::METHODS.to_vec();
    assert_eq!(
        ids,
        vec![
            (4 << 16 | 1, "be3:interface-test/shelf#cover"),
            (4 << 16 | 2, "be3:interface-test/shelf#unlock"),
            (4 << 16 | 3, "be3:interface-test/shelf#pages"),
            (4 << 16 | 6, "be3:interface-test/shelf#shelve"),
            (4 << 16 | 4, "be3:interface-test/shelf#book.new"),
            (4 << 16 | 5, "be3:interface-test/shelf#book.read"),
            (4 << 16 | 7, "be3:interface-test/shelf#book.open_lock"),
        ]
    );
    assert_eq!(
        shelf::method_name(4 << 16 | 5),
        Some("be3:interface-test/shelf#book.read")
    );
}
