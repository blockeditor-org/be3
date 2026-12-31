use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_example_counter::CounterContent;

/// What each frame holds is built apart from the building of the frame.
#[test]
fn a_card_shows_its_picture_as_deep_as_a_document_goes() {
    let counter = Uuid::from_u128(1000);
    let mut entities: Vec<CanvasEntity> = (0..29)
        .map(|index| {
            let size = CanvasPoint::new(200.0, 200.0);
            frame(100 + index, CanvasPoint::default(), size)
        })
        .collect();
    let mut card = placed(1, CanvasShape::Block, CanvasPoint::default());
    card.block = Some(counter);
    entities.push(card);
    for index in 1..entities.len() {
        let holder = entities[index - 1].id;
        entities[index].name_holder(holder);
    }
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&vector(entities), false, &[info]);
    show_pictures(&mut editor);
    assert_eq!(pictures(&editor).len(), 1);
}
