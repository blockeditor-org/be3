use super::*;

/// A resource's method with a secret argument, started with no resource to be a method of, is
/// refused, and the arguments it came with are zeroed though they were never decoded; as are
/// those of a method the interface does not have.
#[test]
fn a_secret_argument_refused_unread_is_zeroed() {
    let mut host = Connection::new(Side::Host);
    let args = be_wasm_ops::wire::encode::<be_wasm_ops::wire::Schema, _>(
        &shelf::__args::ShelfBookOpenLockArgs {
            code: shelf::Code(b"hunter2".to_vec()),
        },
    );
    let mut started = be_wasm_ops::Started {
        op: 1,
        parent: None,
        method: shelf::__args::SHELF_BOOK_OPEN_LOCK,
        args,
    };
    assert!(!started.args.is_empty());
    assert!(Call::accept_in_place(&mut host, &mut started).is_none());
    assert!(started.args.iter().all(|byte| *byte == 0), "{:?}", started.args);

    let mut unknown = be_wasm_ops::Started {
        op: 2,
        parent: None,
        method: u32::MAX,
        args: b"hunter2".to_vec(),
    };
    assert!(Call::accept_in_place(&mut host, &mut unknown).is_none());
    assert!(unknown.args.iter().all(|byte| *byte == 0));
    assert!(!format!("{unknown:?}").contains("104"), "the arguments are not printed");
}
