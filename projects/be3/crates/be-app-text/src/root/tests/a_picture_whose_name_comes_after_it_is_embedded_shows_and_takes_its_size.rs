use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_type_image::ImageContent;

use super::*;

#[test]
fn a_picture_whose_name_comes_after_it_is_embedded_shows_and_takes_its_size() {
    let picture = Uuid::from_u128(0x0a);
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let mut editor: BeuiTest<TextRoot> = BeuiTest::new(open(&host, BLOCK_ID));
    let url = block_url("https://example.com/", ORGANIZATION_ID, picture);
    editor.hold(None, TextBlock::of(&format!("![Image]({url})\n")));
    editor.run();
    let shown = |editor: &BeuiTest<TextRoot>| {
        editor.placed(|content| matches!(content, be_sdk_beui::ChildContent::Block { .. }))
    };
    assert!(shown(&editor).is_none(), "nothing is known of it yet");

    let mut info = BlockInfo::new(
        picture,
        ImageContent::CONTENT_TYPE,
        BlockParent::Block(BLOCK_ID),
    );
    info.set_name("Red.png");
    editor
        .host()
        .set_blocks(BlockQuery::References(BLOCK_ID), vec![info]);
    editor.run();
    let before = shown(&editor).expect("the picture is placed once it is known");
    editor.report_child(before.child, |status| {
        status.state.intrinsic = Some(Vec2::new(600.0, 400.0));
    });
    editor.run();
    let after = shown(&editor).expect("it stays");
    assert_eq!(after.child, before.child);
    editor.snapshot("a_picture_whose_name_comes_after_it_is_embedded_shows_and_takes_its_size");
    assert!(
        after.rect.height() > before.rect.height() + 100.0,
        "{:?} then {:?}",
        before.rect,
        after.rect
    );
}
