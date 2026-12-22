use super::*;

use be_sdk_api::{AccessLevel, Failure};
use be_type_example_counter::CounterContent;

/// An app whose manifest does not set `sharing` opens a block it just made to anyone inside,
/// as the editor framework does for a settings kind, while the server is out of reach. The
/// opening waits for the server to take the create, and goes to the server only then (which
/// answers it, here refusing a kind that is no settings kind), so an id the app named that the
/// server already held, unseen here, could never be opened by it. An editor that closes meanwhile
/// leaves none waiting.
#[test]
fn an_app_opens_a_block_it_made_only_once_the_server_took_it() {
    let mut harness = be_host_testing::Harness::start();
    harness.connect();
    knows(CounterContent::CONTENT_TYPE);
    let own = Uuid::new_v4();
    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    let mut closing = Editor::open(own, CounterContent::CONTENT_TYPE);
    harness.stop_server();
    let open = |editor: &mut Editor| {
        let made = Uuid::now_v7();
        assert_eq!(
            editor.create(made, BlockLocation::Root, Vec::new()),
            Some(Ok(()))
        );
        let opened = editor.ask(|| {
            services::set_access(
                made.into_bytes(),
                be_block_graph::ANYONE_INSIDE.into_bytes(),
                AccessLevel::View,
            )
        });
        (made, opened)
    };
    let (made, opened) = open(&mut editor);
    let taken = || be_host_stack::node(made).is_some_and(|node| node.changed > 0);
    assert!(!taken(), "the server is out of reach");
    assert!(opened.borrow().is_none(), "the opening waits");

    open(&mut closing);
    let waiting = |editor: &Editor| editor.forwarded.serving.services.openings.len();
    assert_eq!(waiting(&closing), 1);
    closing.close();
    assert_eq!(waiting(&closing), 0, "a closed editor's opening waits on");

    harness.start_server();
    editor.until("the opening's answer", |_| opened.borrow().is_some());
    assert!(taken(), "answered before the server took the create");
    let answer = opened.take();
    assert!(
        matches!(&answer, Some(Ok(Err(Failure::Failed(why)))) if why.contains("settings")),
        "the server did not judge the opening: {answer:?}"
    );
}
