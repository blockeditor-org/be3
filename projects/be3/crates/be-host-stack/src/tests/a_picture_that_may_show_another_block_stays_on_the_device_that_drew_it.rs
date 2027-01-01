use super::*;
use be_block_content::THUMBNAIL;
use be_block_graph::{Access, BlockParent};
use be_sdk_api::BlockQuery;
use be_wasm_stack_api::Given;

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

/// Whether the picture kept of `block` is current, if one is kept.
fn current(block: Uuid) -> Option<bool> {
    read(block).kept.map(|kept| kept.current)
}

/// Keeps a picture of `block` as it is now, by an editor that was `given` so much of others.
fn write(block: Uuid, given: Vec<Given>) -> Result<(), String> {
    let header = be_block::ThumbnailHeader {
        source: read(block).source.unwrap_or_default(),
        app: "be3.counter".to_owned(),
        light: false,
        width: 2,
        height: 1,
        intrinsic: None,
        empty: false,
    };
    let kept = thumbnails::keep(block, header, given, b"a picture".to_vec());
    let kept = runtime().block_on(kept);
    flush_and_send();
    kept
}

/// What an editor of `own` was given that asked for what `query` lists, as it stands.
fn listed(own: Uuid, query: BlockQuery) -> Vec<Given> {
    let of = crate::app_graph::query_of(query);
    ask_for(vec![of]);
    wait_until("listed it", |held| held.graph.ready(of));
    let mut given = crate::given::Counted::default();
    given.listed(own, query, &Ok(crate::app_graph::answer(query)));
    given.given()
}

/// A shared thumbnail is read by everyone who reads its block, who may not read all else it shows:
/// one drawn by an editor given anything of another block stays on the device of who drew it. There
/// it goes stale as what that was given changes, and goes once some of it may be read no more.
#[test]
fn a_picture_that_may_show_another_block_stays_on_the_device_that_drew_it() {
    let harness = Harness::start();
    harness.connect();
    let shared = |block| node(block).is_some_and(|node| node.metadata.contains(&THUMBNAIL));
    let plain = counter(BlockParent::Detached);
    // A block's own listing, and one of no reference in it, are of it alone.
    assert_eq!(listed(plain, BlockQuery::Block(plain)), []);
    assert_eq!(listed(plain, BlockQuery::References(plain)), []);
    assert_eq!(write(plain, Vec::new()), Ok(()));
    assert!(shared(plain));
    assert_eq!(
        listed(plain, BlockQuery::References(plain)),
        [],
        "nor its thumbnail"
    );

    let desk = counter(BlockParent::Detached);
    let on_desk = counter(BlockParent::Block(desk));
    let mut given = crate::given::Counted::default();
    given.content(on_desk);
    assert_eq!(write(desk, given.given()), Ok(()));
    assert!(!shared(desk), "though its reader may read what is under it");
    assert_eq!(current(desk), Some(true));
    add(on_desk, 1);
    wait_for_count(on_desk, 2);
    flush_and_send();
    assert_eq!(current(desk), Some(false));

    // The names of others are theirs too, and that there are none is told by nothing it holds.
    let folder = counter(BlockParent::Detached);
    let within = BlockQuery::Children(folder);
    assert_ne!(listed(folder, within), []);
    let inside = counter(BlockParent::Block(folder));
    let given = listed(folder, within);
    assert_eq!(write(folder, given), Ok(()));
    assert!(!shared(folder));
    assert_eq!(current(folder), Some(true));
    set_name(inside, Some("Renamed".to_owned()));
    flush_and_send();
    assert_eq!(current(folder), Some(false));

    // Its thumbnail changes nothing that is listed of it.
    assert_eq!(write(folder, listed(folder, within)), Ok(()));
    assert_eq!(write(inside, Vec::new()), Ok(()));
    assert!(shared(inside));
    assert_eq!(current(folder), Some(true));

    // Kept as a change not settled, over what the server says.
    crate::with_shared_mut(|shared| {
        let known = |node: &mut crate::Node| node.access = Access::KnowExists;
        shared.graph.update(inside, known);
        shared.graph.update(on_desk, known);
    });
    assert_eq!(current(folder), None);
    assert_eq!(current(desk), None);
    let mut given = crate::given::Counted::default();
    given.content(plain);
    let mut given = given.given();
    crate::with_shared_mut(|shared| {
        shared
            .graph
            .update(plain, |node| node.access = Access::KnowExists);
    });
    let refused = Err(thumbnails::MAY_NOT_READ.to_owned());
    assert_eq!(write(desk, given.clone()), refused);
    // One that says it cannot be read, as it then showed, may stay.
    given[0].was = Vec::new();
    assert_eq!(write(desk, given), Ok(()));
    assert_eq!(current(desk), Some(true));
    drop(harness);
}
