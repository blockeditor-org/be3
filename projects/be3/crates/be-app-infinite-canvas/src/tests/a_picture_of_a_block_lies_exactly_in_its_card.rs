use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_example_counter::CounterContent;

/// Close to, one between whole points, and one turned on its side, which is wider than its item is.
#[test]
fn a_picture_of_a_block_lies_exactly_in_its_card() {
    let counter = Uuid::from_u128(100);
    let mut card = placed(1, CanvasShape::Block, CanvasPoint::new(0.37, 0.21));
    card.set_size(CanvasPoint::new(20.3, 14.7));
    card.block = Some(counter);
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let around = |card: &CanvasEntity| {
        let mut behind = slab(2, card.transform().center);
        let size = card.transform().size;
        behind.set_size(CanvasPoint::new(size.x + 2.0, size.y + 2.0));
        behind.turn_to(card.transform().rotation);
        behind.style.fill_color = colored(250, 200, 80);
        behind
    };
    let opened = |card: &CanvasEntity, scale: f32| {
        let mut editor = open(
            &vector([around(card), card.clone()]),
            false,
            std::slice::from_ref(&info),
        );
        let middle = editor.rect_of("infinite-canvas.canvas").center();
        look(&mut editor, middle, scale);
        editor.run();
        editor.available_children();
        editor.run();
        editor.click(middle);
        editor.settle();
        (editor, middle)
    };
    let (mut close, middle) = opened(&card, 16.0);
    close.snapshot("a_picture_of_a_block_lies_exactly_in_its_card.close");
    show_pictures(&mut close);
    let [picture] = pictures(&close)[..] else {
        panic!("one picture is shown");
    };
    let center = card.transform().center;
    // The canvas itself begins at a whole pixel.
    let origin = Pos2::new(middle.x.round(), middle.y.round());
    let off = picture.center() - (origin + Vec2::new(center.x, center.y) * 16.0);
    assert!(off.length() <= 0.05, "{off:?} off its place");

    card.set_size(CanvasPoint::new(240.0, 80.0));
    card.turn_to(std::f32::consts::FRAC_PI_2);
    let (mut turned, _) = opened(&card, 1.0);
    turned.snapshot("a_picture_of_a_block_lies_exactly_in_its_card.turned");
}
