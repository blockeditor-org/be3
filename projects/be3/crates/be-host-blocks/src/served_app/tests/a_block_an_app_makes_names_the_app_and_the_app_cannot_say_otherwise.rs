use super::*;

use be_block_content::CREATED_BY;
use be_type_example_counter::CounterContent;

/// The host names the app that made a block, whatever the app said of it as it made it, and the
/// app cannot rename the maker later.
#[test]
fn a_block_an_app_makes_names_the_app_and_the_app_cannot_say_otherwise() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(CounterContent::CONTENT_TYPE);
    let made = Uuid::now_v7();
    let mut editor = Editor::open(Uuid::new_v4(), CounterContent::CONTENT_TYPE);
    let mut claimed = be_block_content::BlockMetadata::default();
    claimed.insert(&CREATED_BY, &"someone.else".to_owned());

    let asked = editor.create(
        made,
        BlockLocation::Root,
        be_host_stack::app_graph::wire_entries(&claimed.defined),
    );
    assert_eq!(asked, Some(Ok(())));
    be_host_stack::flush_and_send();
    let created_by = || be_host_stack::node(made).and_then(|node| node.metadata.get(&CREATED_BY));
    assert_eq!(created_by().as_deref(), Some("be3.test"));

    let value = claimed.defined.get(&CREATED_BY.id).cloned();
    assert!(editor.denied(|| blocks::act(
        made.into_bytes(),
        be_sdk_api::BlockCommand::Define {
            change: None,
            key: CREATED_BY.id.into_bytes(),
            value,
        },
    )));
    be_host_stack::flush_and_send();
    assert_eq!(created_by().as_deref(), Some("be3.test"));
}
