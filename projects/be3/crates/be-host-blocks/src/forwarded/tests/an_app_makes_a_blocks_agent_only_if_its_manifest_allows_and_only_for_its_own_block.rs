use super::*;

use be_block_graph::BlockParent;
use be_type_example_counter::CounterContent;

/// Whether the host refuses `editor` an agent for `block`.
fn refused(editor: &mut Editor, block: Uuid) -> bool {
    editor.denied(|| services::create_block_agent(block.into_bytes(), "boat VM".to_owned()))
}

/// An app makes agents, and reads what one runs, only if its manifest sets `block_agents`, and
/// makes one only for the block it shows, a block below it, or a block it made that sits alone in
/// the person's Unfiled.
#[test]
fn an_app_makes_a_blocks_agent_only_if_its_manifest_allows_and_only_for_its_own_block() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let unfiled = BlockParent::Block(be_host_stack::unfiled().expect("signed in"));
    let made = |parent: BlockParent, by: &str| {
        let block = Uuid::now_v7();
        let mut metadata = be_block_content::BlockMetadata::default();
        metadata.insert(&be_block_content::CREATED_BY, &by.to_owned());
        be_host_stack::create(
            block,
            CounterContent::CONTENT_TYPE,
            parent,
            metadata,
            None,
            false,
        );
        block
    };
    let own = made(BlockParent::Root, "be3.files");
    let below = made(BlockParent::Block(own), "be3.files");
    let folder = made(BlockParent::Root, "be3.files");

    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    let agent = Uuid::new_v4().into_bytes();
    assert!(refused(&mut editor, own));
    assert!(editor.denied(|| services::rotate_agent_token(agent)));
    assert!(editor.denied(|| services::remove_agent(agent)));
    assert!(editor.denied(|| services::terminal_host_binary("x86_64".to_owned())));
    assert!(editor.denied(services::terminal_host_build));

    let allowed = AppManifest {
        block_agents: true,
        ..app()
    };
    let mut editor = Editor::open_in(&allowed, own, CounterContent::CONTENT_TYPE);
    assert!(!refused(&mut editor, own), "the block it shows");
    assert!(!refused(&mut editor, below), "a block below it");
    assert!(refused(&mut editor, folder), "a block outside its own");

    let terminal = made(unfiled, "be3.test");
    assert!(!refused(&mut editor, terminal), "one it made in Unfiled");
    be_host_stack::set_parent(terminal, BlockParent::Block(folder));
    assert!(refused(&mut editor, terminal), "the same moved out of it");
    let filed_into = made(unfiled, "be3.test");
    made(BlockParent::Block(filed_into), "be3.files");
    assert!(
        refused(&mut editor, filed_into),
        "one something is filed in"
    );
    let anothers = made(unfiled, "be3.other");
    assert!(refused(&mut editor, anothers), "one another app made");
}
