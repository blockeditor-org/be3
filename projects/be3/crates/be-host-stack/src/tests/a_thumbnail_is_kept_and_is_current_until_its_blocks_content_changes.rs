use super::*;
use thumbnails::{ThumbnailAnswer, ThumbnailAsk};

fn request(block: Uuid, request: ThumbnailAsk) -> ThumbnailAnswer {
    let (send, receive) = std::sync::mpsc::channel();
    thumbnails::request(block, request, move |reply| {
        send.send(reply).unwrap();
    });
    receive.recv().expect("thumbnail request answers")
}

fn read(block: Uuid) -> thumbnails::Read {
    let ThumbnailAnswer::Read(Ok(read)) = request(block, ThumbnailAsk::Read) else {
        panic!("the thumbnail is read");
    };
    read
}

fn write(block: Uuid, source: Vec<u8>, picture: &[u8]) -> Result<(), String> {
    let ThumbnailAnswer::Written(written) = request(
        block,
        ThumbnailAsk::Write {
            source,
            app: "be3.counter".to_owned(),
            light: false,
            width: 2,
            height: 1,
            picture: picture.to_vec(),
        },
    ) else {
        panic!("the thumbnail is written");
    };
    written
}

#[test]
fn a_thumbnail_is_kept_and_is_current_until_its_blocks_content_changes() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    let before = read(block);
    assert_eq!(
        before.kept, None,
        "a block has no thumbnail until one is drawn"
    );
    let source = before.source.expect("a block with content has a source");

    let picture = b"a picture".to_vec();
    assert_eq!(write(block, source.clone(), &picture), Ok(()));
    flush_and_send();
    let kept = read(block).kept.expect("the thumbnail is kept");
    assert_eq!(
        (
            kept.header.app.as_str(),
            kept.header.width,
            kept.header.height
        ),
        ("be3.counter", 2, 1)
    );
    assert_eq!(
        kept.header.source, source,
        "it names the content it was drawn from"
    );
    assert_eq!(kept.picture, picture);
    assert!(kept.current);
    assert!(
        node(block).is_some_and(|node| node.metadata.contains(&be_block_content::THUMBNAIL)),
        "the block's metadata names its thumbnail"
    );

    // A rename moves the head, not the content: the picture still shows the block.
    set_name(block, Some("Renamed".to_owned()));
    flush_and_send();
    assert!(read(block).kept.expect("still kept").current);

    // New content makes it stale; it is still read, to show while a new one is drawn.
    add(block, 1);
    wait_for_count(block, 6);
    flush_and_send();
    let stale = read(block).kept.expect("a stale thumbnail is still read");
    assert!(!stale.current);
    assert_eq!(stale.picture, picture);

    // A picture drawn from content that changed while it was drawn is kept as of the source
    // read before the drawing began: stale at once, so it is drawn again.
    let drawn_from = read(block).source.expect("a source");
    add(block, 1);
    wait_for_count(block, 7);
    flush_and_send();
    assert_eq!(write(block, drawn_from, b"an older picture"), Ok(()));
    flush_and_send();
    assert!(!read(block).kept.expect("kept").current);
    drop(harness);
}
