use be_sdk_beui::be_block::{PREFIXES, PrefixRegistryContent, WORKSPACE_TYPE};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::be_block_model::BlockRef;
use be_sdk_beui::{AccessLevel, BlockInfo, BlockParent};

use super::*;

#[test]
fn a_prefix_is_listed_once_its_workspace_may_be_edited() {
    let mut fixture = editor(&[("Title", DatabaseFieldType::String)]);
    let view = fixture.harness.block_id().expect("the view is a block");
    let [workspace, registry] = [1, 2].map(|id| Uuid::from_u128(0xdb_0000 + id));
    let store = fixture.harness.store();
    let mut held = BlockInfo::new(workspace, WORKSPACE_TYPE, BlockParent::Root);
    held.metadata.insert(&PREFIXES, &BlockRef(registry));
    held.access = AccessLevel::View;
    store.add_block(held.clone());
    store.add_block(BlockInfo::new(
        registry,
        PrefixRegistryContent::CONTENT_TYPE,
        BlockParent::Block(workspace),
    ));
    store.add_block(BlockInfo::new(
        view,
        DatabaseViewContent::CONTENT_TYPE,
        BlockParent::Block(workspace),
    ));
    fixture
        .harness
        .hold(Some(registry), PrefixRegistryContent::default());
    fixture.settle();

    fixture.harness.click("database-view.display");
    fixture.settle();
    fixture.harness.click("database-view.prefix");
    fixture.run();
    fixture.harness.type_text("be");
    fixture.settle();
    let listed = |fixture: &Fixture| {
        let registry = fixture
            .harness
            .content::<PrefixRegistryContent>(Some(registry));
        registry.root().databases_with("BE")
    };
    assert!(listed(&fixture).is_empty(), "a viewer lists nothing");

    held.access = AccessLevel::Edit;
    fixture.harness.store().add_block(held);
    fixture.settle();
    assert_eq!(listed(&fixture), [fixture.database]);
}
