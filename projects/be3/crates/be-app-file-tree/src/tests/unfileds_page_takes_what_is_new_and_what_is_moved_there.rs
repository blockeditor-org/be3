use be_sdk_beui::beui::styled::ThemeKind;
use be_sdk_beui::{BlockCommand, ChildContent, PickPurpose, Preferences};

use super::*;

#[test]
fn unfileds_page_takes_what_is_new_and_what_is_moved_there() {
    let unfiled = |id: u128, name: &str| {
        let mut block = BlockInfo::new(Uuid::from_u128(id), PLAIN, BlockParent::Unfiled);
        block.set_name(name);
        block
    };
    let listed = || vec![unfiled(0x20, "Shell"), unfiled(0x30, "Exported canvas")];
    for (theme, painting) in [
        (ThemeKind::Dark, "unfileds_page_on_a_phone"),
        (ThemeKind::Light, "unfileds_page_on_a_light_phone"),
        (ThemeKind::EPaper, "unfileds_page_on_e_paper"),
    ] {
        let mut phone = section_page(FilesSection::Unfiled, listed(), true);
        phone.test.set_preferences(Preferences {
            theme,
            ..Preferences::default()
        });
        phone.settle();
        phone.test.snapshot(painting);
    }

    let mut page = section_page(FilesSection::Unfiled, listed(), false);
    page.test.snapshot("unfileds_page");
    page.new();
    let picker = page.test.placed_picker().expect("New opens the picker");
    let ChildContent::Picker { filter, .. } = picker.content else {
        unreachable!("placed_picker finds a picker")
    };
    assert_eq!(filter.purpose, PickPurpose::New(BlockParent::Unfiled));
    page.test.answer_picker(Ok(None));
    page.settle();

    let [shell, canvas] = [0x20, 0x30].map(Uuid::from_u128);
    let beneath = page.row(shell).center() + Vec2::new(0.0, 140.0);
    let carried = Uuid::from_u128(11);
    for action in [DropAction::Copy, DropAction::Reference] {
        assert!(!page.arrive_from(carried, None, beneath, false, action));
    }
    assert!(page.arrive_from(carried, None, beneath, false, DropAction::Move));
    page.arrive_from(carried, None, beneath, true, DropAction::Move);
    page.settle();
    let block = FilesSection::Unfiled.block(Uuid::nil(), Uuid::nil());
    let asked = page.asked();
    let [(placed, BlockCommand::Place { parent, .. })] = &asked[..] else {
        panic!("the block is moved there, not {asked:?}");
    };
    assert_eq!((*placed, *parent), (carried, BlockParent::Block(block)));

    page.test.pick_menu("file-tree.unfiled.move-unused");
    page.settle();
    let mut deleted: Vec<Uuid> = (page.asked().into_iter())
        .filter(|(_, command)| matches!(command, BlockCommand::Delete { .. }))
        .map(|(id, _)| id)
        .collect();
    deleted.sort();
    assert_eq!(deleted, [shell, canvas]);

    let mut other = section_page(FilesSection::Unfiled, listed(), false);
    assert!(
        !other.arrive_from(shell, None, beneath, false, DropAction::Move),
        "it is there already"
    );
}
