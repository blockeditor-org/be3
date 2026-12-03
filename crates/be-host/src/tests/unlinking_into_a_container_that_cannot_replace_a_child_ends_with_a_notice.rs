use be_block_content::BlockContent;

use super::*;

/// A container whose type cannot put a copy in a child's place refuses an unlink once: the copy
/// is dropped with a notice instead of waiting forever, and nothing is duplicated.
#[test]
fn unlinking_into_a_container_that_cannot_replace_a_child_ends_with_a_notice() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (source, container) = (Uuid::new_v4(), Uuid::new_v4());
    // The account may edit the container, so the copy is asked of its type.
    be_host_stack::create(
        container,
        be_block::SettingsContent::CONTENT_TYPE,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Settings"),
        None,
        false,
    );
    be_host_stack::wait_until("the container is listed, editable", |_| {
        be_host_stack::access(container).can_edit().then_some(())
    });
    let mut core = core();
    core.block_types
        .insert(source, be_block::TagsContent::CONTENT_TYPE);
    core.block_types
        .insert(container, be_block::SettingsContent::CONTENT_TYPE);

    core.transfer(|transfers, host| {
        transfers.queue(
            host,
            source,
            BlockCommand::Unlink {
                container: container.into_bytes(),
            },
        )
    });
    assert_eq!(core.transfers.copies(), 1);
    core.transfer(|transfers, host| transfers.process_pending_copies(host));

    assert!(
        core.transfers.copies() == 0,
        "a refused copy is not tried again"
    );
    assert!(
        notices::shown()
            .iter()
            .any(|notice| notice.refusal && notice.message.contains("still links to the original")),
        "the person is told the container still links to the original"
    );
}
