use super::*;
use be_sdk_beui::ChildContent;
use be_sdk_beui::beui::PointerButton;
use be_type_example_counter::CounterContent;

#[test]
fn a_cards_menu_opens_and_renames_its_block() {
    let counter = Uuid::from_u128(100);
    let mut card = placed(1, CanvasShape::Block, CanvasPoint::default());
    card.set_size(CanvasPoint::new(240.0, 180.0));
    card.block = Some(counter);
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&vector([card.clone()]), false, &[info]);
    let item = format!("infinite-canvas.entity.{}", card.id);
    let choose = |editor: &mut BeuiTest<CanvasRoot>, action: &str| {
        editor.click_with(&*item, PointerButton::Secondary);
        editor.settle();
        let row = format!("infinite-canvas.menu.{action}");
        let label = editor.label(&row);
        editor.click(&*row);
        editor.settle();
        label
    };
    assert_eq!(
        choose(&mut editor, "canvas.open").split(' ').next_back(),
        Some("Open")
    );
    let opened: Vec<Uuid> = editor
        .take_opens()
        .iter()
        .map(|open| open.block_id)
        .collect();
    assert_eq!(opened, [counter]);
    choose(&mut editor, "canvas.rename");
    let form = editor
        .placed(|content| *content == ChildContent::Rename(counter))
        .expect("the host's form for a name is there");
    assert!(form.rect.width() > 0.0);
}
