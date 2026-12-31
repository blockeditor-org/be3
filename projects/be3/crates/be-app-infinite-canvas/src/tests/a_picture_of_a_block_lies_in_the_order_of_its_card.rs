use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_example_counter::CounterContent;

/// Under an arrow drawn over it, and over the shape below it: on the canvas, and in a frame.
#[test]
fn a_picture_of_a_block_lies_in_the_order_of_its_card() {
    let counter = Uuid::from_u128(100);
    let plane = |held_by: Option<u128>, first: u128, y: f32| {
        let at = |x: f32, y: f32| CanvasPoint::new(x, y);
        let mut below = slab(first, at(-60.0, y - 50.0));
        below.style.fill_color = colored(250, 200, 80);
        let mut card = placed(first + 1, CanvasShape::Block, at(0.0, y));
        card.set_size(at(160.0, 120.0));
        card.block = Some(counter);
        let arrow = path(
            Uuid::from_u128(first + 2),
            &[at(-120.0, y + 40.0), at(120.0, y - 20.0)],
        );
        [below, card, arrow].map(|mut entity| {
            if let Some(holder) = held_by {
                entity.name_holder(Uuid::from_u128(holder));
            }
            entity
        })
    };
    let mut entities = plane(None, 1, -90.0).to_vec();
    entities.push(frame(
        9,
        CanvasPoint::new(0.0, 90.0),
        CanvasPoint::new(280.0, 160.0),
    ));
    entities.extend(plane(Some(9), 11, 90.0));
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&vector(entities), false, &[info]);
    editor.available_children();
    editor.run();
    editor.snapshot("a_picture_of_a_block_lies_in_the_order_of_its_card");
}
