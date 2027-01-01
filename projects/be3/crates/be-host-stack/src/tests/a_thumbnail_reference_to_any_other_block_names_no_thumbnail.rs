use super::*;
use be_block_content::{THUMBNAIL, be_block_model::BlockRef};

fn read(block: Uuid) -> Option<thumbnails::Kept> {
    let read = runtime().block_on(thumbnails::read(block, false));
    read.expect("the thumbnail is read").kept
}

fn write(block: Uuid, source: Vec<u8>, picture: &[u8]) -> Result<(), String> {
    let header = be_block::ThumbnailHeader {
        source,
        app: "be3.counter".to_owned(),
        light: false,
        width: 2,
        height: 1,
        intrinsic: None,
        empty: false,
    };
    runtime().block_on(thumbnails::keep(
        block,
        header,
        Vec::new(),
        picture.to_vec(),
    ))
}

/// Whoever may edit a block writes its metadata, so `THUMBNAIL` may name any block: one that is
/// not a thumbnail under this block names none, and the next picture makes a thumbnail in its
/// place. A picture larger than a thumbnail may be is not written.
#[test]
fn a_thumbnail_reference_to_any_other_block_names_no_thumbnail() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    let other = Uuid::new_v4();
    for id in [block, other] {
        make(id, CounterContent::CONTENT_TYPE);
        open(id, CounterContent::CONTENT_TYPE);
        wait_for_count(id, 0);
        add(id, 1);
        wait_for_count(id, 1);
    }
    flush_and_send();
    define(block, vec![THUMBNAIL.definition(Some(&BlockRef(other)))]);
    flush_and_send();
    assert_eq!(
        read(block),
        None,
        "another block's content was read as this one's picture"
    );

    let source = b"its content".to_vec();
    let too_large = Err(thumbnails::TOO_LARGE.to_owned());
    let picture = vec![0; be_block::MAX_THUMBNAIL_BYTES as usize];
    assert_eq!(write(block, source.clone(), &picture), too_large);
    // Nor one that names a source longer than a manifest root's hash could be.
    assert_eq!(write(block, vec![7; 65], b"a picture"), too_large);
    assert_eq!(write(block, source, b"a picture"), Ok(()));
    flush_and_send();
    let kept = read(block).expect("the new thumbnail is read");
    assert_eq!(kept.picture, b"a picture");
    let named = node(block)
        .and_then(|node| node.metadata.get(&THUMBNAIL))
        .map(|named| *named);
    assert!(
        named.is_some_and(|named| named != other),
        "the reference names the new thumbnail, not the block it named before"
    );
    drop(harness);
}
