use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, ChildContent, ChildMode, InteractionMode};

use super::*;

#[test]
fn a_tap_in_an_embedded_canvas_goes_into_it() {
    let canvas = Uuid::from_u128(0x0a);
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let mut info = BlockInfo::new(canvas, Uuid::from_u128(7), BlockParent::Block(BLOCK_ID));
    info.set_name("Canvas");
    host.set_blocks(BlockQuery::References(BLOCK_ID), vec![info]);
    let mut editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID))
        .with_size(Vec2::new(411.0, 760.0))
        .on_phone();
    let url = block_url("https://example.com/", ORGANIZATION_ID, canvas);
    editor.hold(None, TextBlock::of(&format!("above\n![Canvas]({url})\n")));
    editor.run();
    let placed = |editor: &BeuiTest<TextRoot>| {
        editor
            .placed(|content| matches!(content, ChildContent::Block { .. }))
            .expect("the canvas is placed")
    };
    editor.report_child(placed(&editor).child, |status| {
        status.interaction = InteractionMode::Live;
        status.state.intrinsic = Some(Vec2::new(300.0, 200.0));
    });
    editor.run();
    let shown = placed(&editor);
    assert_ne!(shown.mode, ChildMode::Active);
    editor.tap(shown.rect.center());
    editor.run();
    assert_eq!(placed(&editor).mode, ChildMode::Active);
}
