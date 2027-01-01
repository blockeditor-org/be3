use super::*;

fn read(block: Uuid, light: bool) -> thumbnails::Kept {
    let read = runtime().block_on(thumbnails::read(block, light));
    let read = read.expect("the thumbnail is read");
    read.kept.expect("one is kept")
}

fn source(block: Uuid) -> Vec<u8> {
    let read = runtime().block_on(thumbnails::read(block, false));
    let read = read.expect("the thumbnail is read");
    read.source.expect("a block with content has a source")
}

/// Keeps `picture` as drawn in a theme that is `light` or not.
fn write(block: Uuid, light: bool, picture: &[u8]) {
    let header = be_block::ThumbnailHeader {
        source: source(block),
        app: "be3.counter".to_owned(),
        light,
        width: 2,
        height: 1,
        intrinsic: None,
        empty: false,
    };
    let kept = runtime().block_on(thumbnails::keep(
        block,
        header,
        Vec::new(),
        picture.to_vec(),
    ));
    assert_eq!(kept, Ok(()));
    flush_and_send();
}

/// The shared thumbnail is of one theme while it shows the block: one drawn for the other serves
/// this device alone. Once it is stale it is replaced by whoever draws next, in either.
#[test]
fn a_thumbnail_drawn_in_the_other_theme_is_kept_on_this_device_alone() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    write(block, false, b"dark");
    write(block, true, b"light");
    assert_eq!(read(block, false).picture, b"dark");
    let light = read(block, true);
    assert_eq!(light.picture, b"light");
    assert!(light.current && light.header.light);

    add(block, 1);
    wait_for_count(block, 6);
    flush_and_send();
    let stale = read(block, true);
    assert!(!stale.current);
    assert_eq!(stale.picture, b"light", "shown until it is drawn anew");
    write(block, true, b"light again");
    assert!(read(block, true).current);
    assert_eq!(
        read(block, false).picture,
        b"light again",
        "it is the shared one now"
    );
    drop(harness);
}
