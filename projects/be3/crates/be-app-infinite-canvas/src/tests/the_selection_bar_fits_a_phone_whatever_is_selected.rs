use super::*;
use be_sdk_beui::beui::{Key, Modifiers};
use be_type_example_counter::CounterContent;

#[test]
fn the_selection_bar_fits_a_phone_whatever_is_selected() {
    let counter = Uuid::from_u128(100);
    let mut block = placed(3, CanvasShape::Block, CanvasPoint::new(0.0, 0.0));
    block.set_size(CanvasPoint::new(240.0, 160.0));
    block.block = Some(counter);
    let mut locked = slab(4, CanvasPoint::default());
    locked.locked = true;
    let one = slab(1, CanvasPoint::new(-80.0, 0.0));
    let two = slab(2, CanvasPoint::new(80.0, 0.0));
    let cases: [(&str, Vec<CanvasEntity>, &[&str]); 4] = [
        (
            "one_shape",
            vec![one.clone()],
            &["duplicate", "lock", "bring-to-front", "delete"],
        ),
        (
            "several",
            vec![one, two],
            &["duplicate", "group", "lock", "bring-to-front", "delete"],
        ),
        (
            "a_block",
            vec![block],
            &["open", "duplicate", "lock", "bring-to-front", "delete"],
        ),
        ("a_locked_thing", vec![locked], &["duplicate", "unlock"]),
    ];
    for (name, entities, buttons) in cases {
        let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
        let size = Some(Vec2::new(411.0, 760.0));
        let mut editor = open_sized(&vector(entities), false, &[info], size);
        editor.key(Key::A, Modifiers::CTRL);
        editor.settle();
        let of = "infinite-canvas.selection-bar.";
        let shown = shown_under(&editor, of);
        assert_eq!(shown, buttons, "{name}");
        for button in buttons {
            let button = editor.rect_of(&format!("{of}{button}"));
            assert!(
                button.left() >= 0.0 && button.right() <= 411.0,
                "{name}: {button:?}"
            );
        }
        editor.snapshot(&format!("the_selection_bar_on_a_phone_for_{name}"));
    }
}
