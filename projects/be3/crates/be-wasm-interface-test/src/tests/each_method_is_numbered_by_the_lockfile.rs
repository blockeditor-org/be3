use super::*;
use be_wasm_ops::OpKind::{Awaited, Standing, Watched};

/// Each method's id is its interface's id from the repository's projects/be3/interfaces.lock above sixteen
/// bits of its own, as the interface's entry in its crate's lockfile numbers it: `shelf` is
/// interface 4 there, and its methods 1 to 9, numbered in the order they were added. Each says
/// the kind of op it starts: awaited, but for the one marked `#[standing]`, the resource's
/// constructor and the watch.
#[test]
fn each_method_is_numbered_by_the_lockfile() {
    let ids: Vec<(u32, &str, be_wasm_ops::OpKind)> = shelf::METHODS
        .iter()
        .map(|method| (method.id, method.name, method.op))
        .collect();
    assert_eq!(
        ids,
        vec![
            (4 << 16 | 1, "be3:interface-test/shelf#cover", Awaited),
            (4 << 16 | 2, "be3:interface-test/shelf#unlock", Awaited),
            (4 << 16 | 3, "be3:interface-test/shelf#pages", Awaited),
            (4 << 16 | 6, "be3:interface-test/shelf#shelve", Awaited),
            (4 << 16 | 8, "be3:interface-test/shelf#restocked", Standing),
            (4 << 16 | 9, "be3:interface-test/shelf#count", Watched),
            (4 << 16 | 4, "be3:interface-test/shelf#book.new", Standing),
            (4 << 16 | 5, "be3:interface-test/shelf#book.read", Awaited),
            (
                4 << 16 | 7,
                "be3:interface-test/shelf#book.open_lock",
                Awaited
            ),
        ]
    );
    assert_eq!(
        shelf::method(4 << 16 | 5).map(|method| method.name),
        Some("be3:interface-test/shelf#book.read")
    );
}
