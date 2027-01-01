use super::*;
use be_block_graph::BlockParent;
use be_wasm_stack_api::{Given, GivenOf};

/// A picture shows more blocks than the mirror lists after a start: the server is asked of all of
/// them at once, so the picture is not drawn again, and goes once one of them is there no more. What one's
/// content stands at is the head just read, though nothing lists it.
#[test]
fn a_picture_of_more_blocks_than_the_mirror_lists_is_kept() {
    let harness = Harness::start();
    harness.connect();
    let make = |parent| {
        let block = Uuid::new_v4();
        make_in(block, CounterContent::CONTENT_TYPE, parent);
        block
    };
    let folder = make(BlockParent::Detached);
    let inside: Vec<Uuid> = (0..40).map(|_| make(BlockParent::Block(folder))).collect();
    let edited = inside[0];
    for block in [folder, edited] {
        open(block, CounterContent::CONTENT_TYPE);
        wait_for_count(block, 0);
        add(block, 1);
        wait_for_count(block, 1);
    }
    flush_and_send();
    let mut given = crate::given::Counted::default();
    given.content(edited);
    let mut given = given.given();
    given.extend(inside[1..].iter().map(|block| Given {
        of: GivenOf::Access(*block),
        was: crate::given::NO_CONTENT.to_vec(),
    }));
    let read = || {
        let read = runtime().block_on(thumbnails::read(folder, false));
        read.expect("the thumbnail is read")
    };
    let header = be_block::ThumbnailHeader {
        source: read().source.unwrap_or_default(),
        app: "be3.counter".to_owned(),
        light: false,
        width: 2,
        height: 1,
        intrinsic: None,
        empty: false,
    };
    let stood = given[0].was.clone();
    let kept = thumbnails::keep(folder, header.clone(), given.clone(), b"a picture".to_vec());
    assert_eq!(runtime().block_on(kept), Ok(()));

    let unlist = || {
        crate::with_shared_mut(|shared| {
            for block in &inside {
                shared.graph.forget(*block);
            }
        });
    };
    unlist();
    let kept = read().kept.expect("all it shows may be read");
    assert!(kept.current);
    let content = |given: &Given| (given.of == GivenOf::Content(edited)).then(|| given.was.clone());
    assert_eq!(kept.given.iter().find_map(content), Some(stood));

    let more = Given {
        of: GivenOf::More,
        was: Vec::new(),
    };
    let unfollowed = [given.clone(), vec![more]].concat();
    let newer = thumbnails::keep(folder, header.clone(), unfollowed, b"a newer one".to_vec());
    assert_eq!(runtime().block_on(newer), Ok(()));
    let kept = read().kept.expect("the one before stays");
    assert_eq!(
        kept.picture, b"a picture",
        "one that is not followed whole is for this start alone"
    );
    unlist();

    let gone = Given {
        of: GivenOf::Access(Uuid::new_v4()),
        was: crate::given::NO_CONTENT.to_vec(),
    };
    given.push(gone);
    let kept = thumbnails::keep(folder, header, given, b"a picture".to_vec());
    assert_eq!(runtime().block_on(kept), Ok(()));
    unlist();
    assert!(read().kept.is_none(), "it shows one that is there no more");
}
