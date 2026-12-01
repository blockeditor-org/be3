use super::*;
use thumbnails::{Answered, Asked};

fn request(block: Uuid, request: Asked) -> Answered {
    let (send, receive) = std::sync::mpsc::channel();
    thumbnails::request(block, request, move |reply| {
        send.send(reply).unwrap();
    });
    receive.recv().expect("thumbnail request answers")
}

fn read(block: Uuid) -> Option<thumbnails::Kept> {
    let Answered::Read(Ok(kept)) = request(block, Asked::Read) else {
        panic!("the thumbnail is read");
    };
    kept
}

#[test]
fn a_thumbnail_is_kept_and_is_current_until_its_blocks_content_changes() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    assert_eq!(read(block), None, "a block has no thumbnail until one is drawn");

    let picture = b"a picture".to_vec();
    let Answered::Written(written) = request(
        block,
        Asked::Write {
            app: "be3.counter".to_owned(),
            width: 2,
            height: 1,
            picture: picture.clone(),
        },
    ) else {
        panic!("the thumbnail is written");
    };
    assert_eq!(written, Ok(()));
    flush_and_send();
    let kept = read(block).expect("the thumbnail is kept");
    assert_eq!(
        (kept.header.app.as_str(), kept.header.width, kept.header.height),
        ("be3.counter", 2, 1)
    );
    assert!(!kept.header.source.is_empty(), "it names the content it shows");
    assert_eq!(kept.picture, picture);
    assert!(kept.current);
    assert!(
        node(block).is_some_and(|node| node.metadata.contains(&be_block_content::THUMBNAIL)),
        "the block's metadata names its thumbnail"
    );

    // A rename moves the head, not the content: the picture still shows the block.
    set_name(block, Some("Renamed".to_owned()));
    flush_and_send();
    assert!(read(block).expect("still kept").current);

    // New content makes it stale; it is still read, to show while a new one is drawn.
    add(block, 1);
    wait_for_count(block, 6);
    flush_and_send();
    let stale = read(block).expect("a stale thumbnail is still read");
    assert!(!stale.current);
    assert_eq!(stale.picture, picture);
    drop(harness);
}
