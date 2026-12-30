use super::*;

/// The block a stored file becomes is made once the file was read. If another organization was
/// opened meanwhile, none is made, and the answer says so.
#[test]
fn a_file_read_before_its_organization_closed_makes_no_block_in_another() {
    let harness = Harness::start();
    harness.connect();
    let holder = Uuid::new_v4();
    make(holder, CounterContent::CONTENT_TYPE);
    open(holder, CounterContent::CONTENT_TYPE);
    add(holder, 1);
    wait_for_count(holder, 1);
    let part = runtime()
        .block_on(files::store_dropped(holder, 1, b"# Notes\n".to_vec(), true))
        .expect("the file is stored")
        .expect("its last chunk names its part");
    let block = Uuid::now_v7();
    let imported = files::import_stored(
        block,
        ("notes.md".to_owned(), be_sdk_api::ops::encode(&part)),
        None,
        be_block_graph::BlockParent::Root,
        None,
        || true,
    );
    // Read by now, as the worker takes what it is sent in order.
    flush_and_send();

    stop();
    harness.connect_personal();
    assert_eq!(
        runtime().block_on(imported),
        Err("The organization was closed before the import was done.".to_owned())
    );
    assert!(node(block).is_none());
}
