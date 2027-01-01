use super::*;
use be_block_client::Write;
use be_block_content::{THUMBNAIL, be_block_model::BlockRef};
use be_block_graph::{BlockParent, THUMBNAIL_TYPE};

/// A thumbnail anyone who may edit its block can write: a damaged one is no thumbnail, for the next
/// picture to take its place.
#[test]
fn a_thumbnail_that_does_not_decode_is_none_and_is_replaced() {
    let harness = Harness::start();
    harness.connect();
    let (block, damaged) = (Uuid::new_v4(), Uuid::new_v4());
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    make_in(damaged, THUMBNAIL_TYPE, BlockParent::Block(block));
    let peer = crate::wait_until("has its peer", |shared| shared.peer.clone());
    let garbage = Write::encoded(THUMBNAIL_TYPE, &b"no thumbnail"[..], None);
    runtime()
        .block_on(peer.seal(damaged, garbage))
        .expect("the damaged one is written");
    define(block, vec![THUMBNAIL.definition(Some(&BlockRef(damaged)))]);
    flush_and_send();

    let read = || {
        let read = runtime().block_on(thumbnails::read(block, false));
        read.expect("the thumbnail is read")
    };
    let before = read();
    assert_eq!(before.kept, None);
    let header = be_block::ThumbnailHeader {
        source: before.source.expect("the block has content"),
        app: "be3.counter".to_owned(),
        light: false,
        width: 2,
        height: 1,
        intrinsic: None,
        empty: false,
    };
    let kept = runtime().block_on(thumbnails::keep(
        block,
        header,
        Vec::new(),
        b"a picture".to_vec(),
    ));
    assert_eq!(kept, Ok(()));
    flush_and_send();
    let kept = read().kept.expect("the new one is read");
    assert_eq!(kept.picture, b"a picture");
    assert!(kept.current);
    let named = node(block).and_then(|node| node.metadata.get(&THUMBNAIL).map(|named| *named));
    assert_eq!(named, Some(damaged), "in the same place");
    drop(harness);
}
