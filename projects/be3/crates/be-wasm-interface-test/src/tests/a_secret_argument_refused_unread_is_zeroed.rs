use super::*;

/// A resource's method with a secret argument, started with no resource to be a method of, is
/// refused, and the arguments it came with are zeroed though they were never decoded; as are
/// those of a method the interface does not have. A call never prints them.
#[test]
fn a_secret_argument_refused_unread_is_zeroed() {
    let mut host = Connection::new(Side::Host);
    let args = be_wasm_ops::encode(&shelf::__args::ShelfBookOpenLockArgs {
        code: shelf::Code(b"hunter2".to_vec()),
    });
    let mut started = be_wasm_ops::Started::new(1, None, shelf::__args::SHELF_BOOK_OPEN_LOCK, args);
    assert!(!started.args().is_empty());
    assert!(Call::accept_in_place(&mut host, &mut started).is_none());
    assert!(
        started.args().iter().all(|byte| *byte == 0),
        "{:?}",
        started.args()
    );

    let mut unknown = be_wasm_ops::Started::new(2, None, u32::MAX, b"hunter2".to_vec());
    assert!(Call::accept_in_place(&mut host, &mut unknown).is_none());
    assert!(unknown.args().iter().all(|byte| *byte == 0));

    // A call never prints its arguments.
    let unread = be_wasm_ops::Started::new(3, None, 7, b"hunter2".to_vec());
    assert_eq!(
        format!("{unread:?}"),
        "Started { op: 3, parent: None, method: 7, args: 7 bytes }"
    );
}
