use super::*;

#[test]
fn a_link_naming_another_organization_shows_a_block_that_is_here() {
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let another = Uuid::from_u128(0x0f);
    let gone = Uuid::from_u128(0x0b);
    let link = |block: Uuid| block_url("https://example.com/", another, block);
    let came = linked(Uuid::from_u128(7), "Came along");
    host.set_blocks(BlockQuery::References(BLOCK_ID), vec![came]);
    host.set_blocks(BlockQuery::Block(gone), Vec::new());
    let mut editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID));
    let text = format!("one {}\n\ntwo {}\n", link(LINKED), link(gone));
    editor.hold(None, TextBlock::of(&text));
    editor.run();

    assert!(shows(&editor, "Came along"));
    assert!(!shows(&editor, &link(LINKED)));
    // One of what is not here stays the link it is, and is said to be missing nowhere.
    assert!(shows(&editor, &link(gone)));
    assert!(!shows(&editor, "Block unavailable"));
}
