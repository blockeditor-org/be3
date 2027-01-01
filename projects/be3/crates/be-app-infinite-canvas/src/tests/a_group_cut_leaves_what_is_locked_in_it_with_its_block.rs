use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn a_group_cut_leaves_what_is_locked_in_it_with_its_block() {
    let group = group();
    let [mut cut, mut locked] = [1, 2].map(|index| {
        let mut card = card();
        card.id = Uuid::from_u128(index);
        card.block = Some(Uuid::from_u128(index + 10));
        card.center_at(CanvasPoint::new(index as f32 * 200.0 - 300.0, 0.0));
        card
    });
    locked.locked = true;
    cut.name_holder(group.id);
    locked.name_holder(group.id);
    let mut editor = editor(&[group.clone(), cut.clone(), locked.clone()]);
    editor.click(editor.rect_of("infinite-canvas.canvas").center());
    editor.key(Key::A, Modifiers::CTRL);
    editor.key(Key::X, Modifiers::CTRL);

    let left: Vec<_> = entities(&editor).iter().map(|held| held.id).collect();
    assert_eq!(left, [group.id, locked.id]);
    let cuts: Vec<_> = (editor.take_requests().into_iter())
        .filter_map(|call| match call {
            be_sdk_test::HostCall::CutBlocks { blocks, .. } => Some(blocks),
            _ => None,
        })
        .filter(|blocks| !blocks.is_empty())
        .collect();
    assert_eq!(cuts, [cut.block.into_iter().collect::<Vec<_>>()]);
    assert_eq!(editor.take_reported_failures(), Vec::<String>::new());
}
