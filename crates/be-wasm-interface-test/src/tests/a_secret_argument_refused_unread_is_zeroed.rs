use super::*;

/// A resource's method with a secret argument, started with no resource to be a method of, is
/// refused, and the arguments it came with are zeroed though they were never decoded; as are
/// those of a method the interface does not have. Neither a call nor its frame prints them.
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

    // Neither a call nor the frame it came in prints its arguments.
    let unread = be_wasm_ops::Started {
        op: 3,
        parent: None,
        method: 7,
        args: b"hunter2".to_vec(),
    };
    assert_eq!(
        format!("{unread:?}"),
        "Started { op: 3, parent: None, method: 7, args: 7 bytes }"
    );
    let frame = be_wasm_ops::Frame::Start {
        op: 3,
        parent: None,
        method: 7,
        args: b"hunter2".to_vec(),
    };
    assert_eq!(
        format!("{frame:?}"),
        "Start { op: 3, parent: None, method: 7, args: 7 bytes }"
    );
}
