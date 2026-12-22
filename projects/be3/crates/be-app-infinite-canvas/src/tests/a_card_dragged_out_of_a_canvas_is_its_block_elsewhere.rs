use super::*;
use be_sdk_beui::beui::clipboard::{Blocks, CanvasItems};

/// A card carried out of its canvas is the card to another canvas, and the block it shows to
/// what takes blocks alone, as a copy of it is; a canvas that can only be read takes neither.
#[test]
fn a_card_dragged_out_of_a_canvas_is_its_block_elsewhere() {
    let block = Uuid::from_u128(77);
    let shown = CanvasEntity {
        block: Some(block),
        ..card()
    };
    let mut source = editor(std::slice::from_ref(&shown));
    source.click("infinite-canvas.dock.tool.Select");
    let home = source.rect_of(&format!("infinite-canvas.entity.{}", shown.id));
    source.down(home.center(), PointerButton::Primary);
    source.hover(home.center() + Vec2::new(40.0, 0.0));
    source.hover(be_sdk_beui::beui::pos2(-20.0, home.center().y));
    let drags = source.take_drags();
    let [Some(start)] = &drags[..] else {
        panic!("it left the canvas: {drags:?}");
    };
    let blocks = start
        .items
        .iter()
        .find_map(|item| item.decode::<Blocks>())
        .expect("its block");
    assert_eq!(
        blocks
            .blocks
            .iter()
            .map(|block| block.id)
            .collect::<Vec<_>>(),
        [block]
    );
    assert!(
        start.items[0].decode::<CanvasItems>().is_some(),
        "the card first"
    );

    let mut target = editor(&[]);
    target.host().set_editable(false);
    target.run();
    let at = target.rect_of("infinite-canvas.canvas").center();
    for dropped in [false, true] {
        let items = start.items.clone();
        target.drag_items(at, items, dropped, be_sdk_beui::DropAction::Move);
        target.run();
        assert!(!target.said().accepts_drag);
        assert!(!target.shown("infinite-canvas.arriving"));
    }
    assert_eq!(target.take_drops(), [None]);
    assert!(entities(&target).is_empty());
}
