use super::*;
use be_block_content::THUMBNAIL;
use be_block_graph::{Access, BlockParent};

fn counter(parent: BlockParent) -> Uuid {
    let block = Uuid::new_v4();
    make_in(block, CounterContent::CONTENT_TYPE, parent);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    block
}

fn read(block: Uuid) -> thumbnails::Read {
    let read = runtime().block_on(thumbnails::read(block, false));
    read.expect("the thumbnail is read")
}

/// Keeps a picture of `block` as it is now, showing `inside` in it.
fn write(block: Uuid, inside: &[Uuid]) -> Result<(), String> {
    let source = |block| read(block).source.unwrap_or_default();
    let nested = inside.iter().map(|inside| be_block::NestedSource {
        block: *inside,
        source: Some(source(*inside)),
    });
    let header = be_block::ThumbnailHeader {
        source: source(block),
        nested: nested.collect(),
        app: "be3.counter".to_owned(),
        light: false,
        width: 2,
        height: 1,
    };
    let kept = thumbnails::keep(block, header, b"a picture".to_vec());
    let kept = runtime().block_on(kept);
    flush_and_send();
    kept
}

/// A shared thumbnail is read by everyone who reads its block, so a picture that shows a private
/// block inside it stays on the device of who drew it. So does one of more blocks than a thumbnail
/// names. None is shown to who may not read all that is in it.
#[test]
fn a_picture_is_shared_only_if_every_reader_of_its_block_may_read_what_it_shows() {
    let harness = Harness::start();
    harness.connect();
    let shared = |block| node(block).is_some_and(|node| node.metadata.contains(&THUMBNAIL));
    let private = counter(BlockParent::Detached);

    let desk = counter(BlockParent::Detached);
    let on_desk = counter(BlockParent::Block(desk));
    assert_eq!(write(desk, &[on_desk, private]), Ok(()));
    assert!(
        !shared(desk),
        "the private block would be seen by who reads the desk"
    );
    assert!(
        read(desk).kept.is_some_and(|kept| kept.current),
        "it serves this device"
    );

    let board = counter(BlockParent::Detached);
    let (inside, deeper) = {
        let inside = counter(BlockParent::Block(board));
        (inside, counter(BlockParent::Block(inside)))
    };
    assert_eq!(write(board, &[inside, deeper]), Ok(()));
    assert!(shared(board));

    let many = counter(BlockParent::Detached);
    let crowd: Vec<Uuid> = (0..=thumbnails::MAX_NESTED).map(|_| inside).collect();
    assert_eq!(write(many, &crowd), Ok(()));
    assert!(!shared(many));

    // Neither the shared one nor one this device keeps outlasts the access to what it shows.
    let album = counter(BlockParent::Detached);
    assert_eq!(write(album, &[private, deeper]), Ok(()));
    assert!(read(album).kept.is_some());
    crate::with_shared_mut(|shared| {
        // Kept as a change not settled, over what the server says.
        shared
            .graph
            .update(deeper, |node| node.access = Access::KnowExists);
    });
    assert_eq!(read(board).kept, None);
    assert_eq!(read(album).kept, None);
    let refused = Err(thumbnails::MAY_NOT_READ.to_owned());
    assert_eq!(write(board, &[deeper]), refused);
    drop(harness);
}
