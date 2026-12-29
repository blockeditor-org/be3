use super::*;

use be_block_graph::BlockParent;
use be_sdk_api::{BlockCommand, VersionCommand};
use be_type_example_counter::CounterContent;

/// A host component runs unattended, so the host keeps it to its own block and the blocks below
/// it and refuses it whatever would ask a person (projects/be3/guides/apps/host_services.md, "Host
/// components"), whatever the app asks and its manifest allows.
#[test]
fn a_host_component_reaches_only_its_own_block_and_asks_no_one() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [own, below, elsewhere] = std::array::from_fn(|_| Uuid::now_v7());
    for (block, parent) in [
        (own, BlockParent::Root),
        (below, BlockParent::Block(own)),
        (elsewhere, BlockParent::Root),
    ] {
        be_host_stack::create(
            block,
            CounterContent::CONTENT_TYPE,
            parent,
            Default::default(),
            None,
            false,
        );
    }
    let app = AppManifest {
        sharing: true,
        block_agents: true,
        ..app()
    };
    let role = InstanceRole::Host(
        Uuid::new_v4(),
        EditorBlock {
            id: own,
            block_type: CounterContent::CONTENT_TYPE,
            view_block: None,
        },
    );
    let mut host = Editor::open_as(&app, role);
    let mut refuses =
        |block: Uuid, command: BlockCommand| host.denied(|| blocks::act(block, command));

    assert!(!refuses(own, BlockCommand::Undo), "its own block");
    assert!(!refuses(below, BlockCommand::Undo), "a block below it");
    assert!(refuses(elsewhere, BlockCommand::Undo), "any other block");
    assert!(
        refuses(own, BlockCommand::Leave),
        refuses(own, BlockCommand::DiscardUnsent),
        "leaving its own block, which would change the account's membership"
    );
    assert!(
        refuses(own, BlockCommand::Version(VersionCommand::Fork)),
        "a fork, placed where the service picks"
    );
    assert_eq!(
        host.create(
            Uuid::now_v7(),
            be_sdk_api::BlockParent::Root,
            Default::default()
        ),
        Some(Err(OpError::Denied)),
        "a block made at the root"
    );
    assert_eq!(
        host.create(
            Uuid::now_v7(),
            be_sdk_api::BlockParent::Block(own),
            Default::default()
        ),
        Some(Ok(())),
        "a block made in its own"
    );

    assert!(
        host.denied(|| services::pick_file(Default::default())),
        "a file picked by a person"
    );
    assert!(
        host.denied(|| services::list_access(own)),
        "who has its block, though its app may share"
    );
    assert!(
        host.denied(|| services::create_block_agent(own, "helper".to_owned())),
        "an agent for its block, though its app may make them"
    );
}
