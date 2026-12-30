use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{ChildMode, InteractionMode};
use be_type_example_counter::CounterContent;

/// The same card shown again, as once its deletion is undone, is one that nobody has entered.
#[test]
fn an_editor_entered_is_left_as_its_card_goes() {
    let counter = Uuid::new_v4();
    let mut card = entity(Uuid::from_u128(1));
    card.shape = CanvasShape::Editor;
    card.block = Some(counter);
    card.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(240.0, 180.0),
        0.0,
    ));
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&Canvas::with_entities([card.clone()]), false, &[info]);
    let shown = |editor: &mut BeuiTest<CanvasRoot>| {
        for _ in 0..2 {
            editor.report_children(|_, status| {
                status.interaction = InteractionMode::Live;
                status.capabilities.pan_and_zoom = true;
            });
            editor.run();
        }
        editor.children()[0].mode
    };
    assert_eq!(shown(&mut editor), ChildMode::Passive);
    editor.click(editor.children()[0].rect.center());
    assert!(matches!(shown(&mut editor), ChildMode::Active(_)));

    apply(
        &mut editor,
        InfiniteCanvasOperation::Remove { ids: vec![card.id] },
    );
    editor.run();
    apply(
        &mut editor,
        InfiniteCanvasOperation::Add {
            entity: Box::new(card),
            pixels: None,
        },
    );
    editor.run();
    assert_eq!(shown(&mut editor), ChildMode::Passive);
}
