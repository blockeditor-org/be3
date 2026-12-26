use super::*;

use be_sdk_api::BlockQuery;
use be_type_example_counter::CounterContent;

#[derive(Debug, PartialEq, Eq)]
enum Sent {
    Blocks,
    Failed(String),
}

/// What the editor's listing was told since, once it was told something: the graph's change,
/// told as the page takes it, is what a step waits for, and one told while it stepped stays in
/// `changes`, so the wait does not miss it.
fn told(
    editor: &mut Editor,
    listing: &Rc<RefCell<Vec<BlockValue>>>,
    changes: &be_host_stack::ChangeWatch,
) -> Vec<Sent> {
    loop {
        changes.take();
        editor.step();
        let told: Vec<Sent> = listing
            .take()
            .into_iter()
            .map(|value| match value {
                BlockValue::Blocks(Ok(_)) => Sent::Blocks,
                BlockValue::Blocks(Err(error)) => Sent::Failed(error.to_string()),
                other => panic!("not a listing: {other:?}"),
            })
            .collect();
        if !told.is_empty() {
            return told;
        }
        be_host_stack::take_updates_or_wait("the listing", || changes.take().graph);
    }
}

/// A listing the host could not load reaches the editor watching it as failed, not as an empty
/// one, and once; once a retry loads it, it is told the listing again.
#[test]
fn a_listing_the_host_could_not_load_reaches_the_app_as_failed() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = Uuid::new_v4();
    be_host_stack::create(
        folder,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    let changes = be_host_stack::ChangeWatch::new();
    let mut editor = Editor::open(folder, CounterContent::CONTENT_TYPE);
    let listing = editor.watch(BlockSubject::Blocks(BlockQuery::Children(
        folder.into_bytes(),
    )));
    let children = be_host_stack::Query::Children(folder);
    be_host_stack::wait_until("loaded the listing", |shared| {
        shared.graph.ready(children).then_some(())
    });
    while told(&mut editor, &listing, &changes).last() != Some(&Sent::Blocks) {}

    be_host_stack::fail_listings(children, "Couldn't load what's inside this block");
    assert_eq!(
        told(&mut editor, &listing, &changes),
        [Sent::Failed(
            "Couldn't load what's inside this block".to_owned()
        )],
        "a listing the host could not load is not an empty one"
    );
    editor.step();
    assert!(listing.borrow().is_empty(), "a failure is told once");

    be_host_stack::refetch(children);
    assert_eq!(
        told(&mut editor, &listing, &changes),
        [Sent::Blocks],
        "once a retry loads it, the listing is told again"
    );
}
