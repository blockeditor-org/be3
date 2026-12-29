use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, ChildContent, ChildMode, InteractionMode};

use super::*;

#[test]
fn a_block_in_a_text_is_left_whenever_the_host_takes_it_back_and_entered_again_by_a_tap() {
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
    let tap = |editor: &mut BeuiTest<TextRoot>| {
        editor.tap(placed(editor).rect.center());
        editor.run();
        placed(editor).mode
    };
    let told = |editor: &mut BeuiTest<TextRoot>, active: bool, taken_back: u64| {
        editor.report_children(|_, status| {
            status.interaction = InteractionMode::Live;
            status.active = active;
            status.taken_back = taken_back;
        });
        editor.run();
        placed(editor).mode
    };

    // What the host said before it was entered takes nothing back.
    assert_eq!(tap(&mut editor), ChildMode::Active(1));
    assert_eq!(told(&mut editor, false, 0), ChildMode::Active(1));

    // Taken back before the host ever said that it is active.
    assert_eq!(told(&mut editor, false, 1), ChildMode::Passive);

    // Entered again, by a tap the text hears twice, the second as the host has it active already.
    assert_eq!(tap(&mut editor), ChildMode::Active(2));
    assert_eq!(told(&mut editor, true, 0), ChildMode::Active(2));
    assert_eq!(tap(&mut editor), ChildMode::Active(3));
    assert_eq!(told(&mut editor, false, 3), ChildMode::Passive);

    // A tap that comes before the text hears that it was taken back asks for it anew.
    assert_eq!(tap(&mut editor), ChildMode::Active(4));
    assert_eq!(told(&mut editor, true, 0), ChildMode::Active(4));
    assert_eq!(tap(&mut editor), ChildMode::Active(5));
    assert_eq!(told(&mut editor, false, 4), ChildMode::Active(5));
}
