use be_sdk_beui::AccessLevel;

use super::*;

#[test]
fn a_block_that_cannot_be_shown_says_so_in_a_line() {
    let mut hidden = BlockInfo::new(LINKED, ImageContent::CONTENT_TYPE, BlockParent::Root);
    hidden.parent = None;
    hidden.author = None;
    hidden.access = AccessLevel::KnowExists;
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let line = |name: &str, block: Uuid| {
        let url = block_url("https://example.com/", ORGANIZATION_ID, block);
        format!("![{name}]({url})\n")
    };
    let [gone, new] = [0x0b, 0x0c].map(Uuid::from_u128);
    let text = line("Blue.png", LINKED) + &line("Gone.png", gone);
    host.set_blocks(BlockQuery::References(BLOCK_ID), vec![hidden]);
    let mut editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID));
    editor.hold(None, TextBlock::of(&text));
    editor.run();
    assert!(shown_block(&editor).is_none());
    assert!(shows(&editor, "No access") && shows(&editor, "Blue.png"));
    assert!(shows(&editor, "Block unavailable") && shows(&editor, "Gone.png"));

    // One just put in is heard of a moment later.
    peer_insert(&mut editor, 0, &line("New.png", new));
    editor.run();
    assert!(shows(&editor, "New.png"));
    let document = editor.document();
    let root = document.root().expect("the text shows");
    let told = document.texts_within(root).into_iter();
    let unavailable = told.filter(|text| document.text(*text) == "Block unavailable");
    assert_eq!(unavailable.count(), 1, "the one gone alone");
    drop(document);
    editor.snapshot("a_block_that_cannot_be_shown_says_so_in_a_line");
}
