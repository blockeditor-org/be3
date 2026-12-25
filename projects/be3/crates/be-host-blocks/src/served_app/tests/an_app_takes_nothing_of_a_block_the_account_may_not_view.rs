use super::*;

use be_block_graph::Access;
use be_sdk_api::{Failure, FileSave};
use be_type_example_counter::CounterContent;

/// A block the account knows of and may not view is neither copied, exported nor read as a
/// file for an app that names it.
#[test]
fn an_app_takes_nothing_of_a_block_the_account_may_not_view() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let ((hidden, _), (own, _)) = (saved_counter(), saved_counter());
    be_host_stack::simulate_access(hidden, Some(Access::KnowExists));
    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    let id = hidden.into_bytes();

    let copied = editor.ask(|| services::copy_blocks(id, BlockLocation::Block(own.into_bytes())));
    assert_eq!(copied.take(), Some(Ok(Err(Failure::Denied))));
    let read = editor.ask(|| services::read_plain_file(id));
    assert_eq!(read.take(), Some(Ok(Err(Failure::Denied))));
    let exported = editor.ask(|| services::export_block(id));
    assert_eq!(
        exported.take(),
        Some(Ok(FileSave::Failed(
            "You can't view this block.".to_owned()
        )))
    );
}
