use super::*;
use be_block_content::{THUMBNAIL, be_block_model::BlockRef};
use thumbnails::{ThumbnailAnswer, ThumbnailAsk};

fn request(block: Uuid, request: ThumbnailAsk) -> ThumbnailAnswer {
    let (send, receive) = std::sync::mpsc::channel();
    thumbnails::request(block, request, move |reply| {
        send.send(reply).unwrap();
    });
    receive.recv().expect("thumbnail request answers")
}

fn write(block: Uuid, picture: Vec<u8>) -> Result<(), String> {
    let ThumbnailAnswer::Written(written) = request(
        block,
        ThumbnailAsk::Write {
            source: b"its content".to_vec(),
            app: "be3.counter".to_owned(),
            light: false,
            width: 1,
            height: 1,
            picture,
        },
    ) else {
        panic!("a write answers written");
    };
    written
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
    let ThumbnailAnswer::Read(Ok(read)) = request(block, ThumbnailAsk::Read) else {
        panic!("the thumbnail is read");
    };
    assert_eq!(
        read.kept, None,
        "another block's content was read as this one's picture"
    );

    assert_eq!(
        write(block, vec![0; be_block::MAX_THUMBNAIL_BYTES as usize]),
        Err(thumbnails::TOO_LARGE.to_owned())
    );
    // Nor one that names a source longer than a manifest root's hash could be.
    let ThumbnailAnswer::Written(written) = request(
        block,
        ThumbnailAsk::Write {
            source: vec![7; 65],
            app: "be3.counter".to_owned(),
            light: false,
            width: 1,
            height: 1,
            picture: b"a picture".to_vec(),
        },
    ) else {
        panic!("a write answers written");
    };
    assert_eq!(written, Err(thumbnails::TOO_LARGE.to_owned()));
    assert_eq!(write(block, b"a picture".to_vec()), Ok(()));
    flush_and_send();
    let ThumbnailAnswer::Read(Ok(thumbnails::Read {
        kept: Some(kept), ..
    })) = request(block, ThumbnailAsk::Read)
    else {
        panic!("the new thumbnail is read");
    };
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
