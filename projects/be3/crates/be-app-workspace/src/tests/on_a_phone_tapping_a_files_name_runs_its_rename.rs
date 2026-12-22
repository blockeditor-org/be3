use be_sdk_beui::{InteractionMode, MenuCommand, MenuEntry, MenuPin};

use super::*;

#[test]
fn on_a_phone_tapping_a_files_name_runs_its_rename() {
    let (mut fixture, notes) = editor_sized(Some(Vec2::new(390.0, 800.0)));
    fixture.test.catalog(catalog());
    let mut info = be_sdk_beui::BlockInfo::new(notes, SHOWN_TYPE, BlockParent::Root);
    info.set_name("Notes");
    fixture.test.store().add_block(info);
    show(&mut fixture, notes, None);
    let child = fixture
        .test
        .children()
        .iter()
        .find(|placement| placement.content.block_id() == Some(notes.into_bytes()))
        .expect("the block is on show")
        .child;
    fixture.settle();
    fixture.test.settle();
    assert!(
        !fixture.test.shown("dock.title.cue"),
        "a name nothing renames shows no cue"
    );
    fixture.test.report_children(|placement, status| {
        status.interaction = InteractionMode::Live;
        if placement.child == child {
            status.frame.menu = MenuEntry::flatten(&[MenuEntry::Command(MenuCommand {
                id: "editor.rename".into(),
                label: "Rename".into(),
                glyph: "pencil-line".into(),
                enabled: true,
                pin: MenuPin::Title,
                ..MenuCommand::default()
            })]);
        }
    });
    fixture.settle();
    fixture.test.settle();
    assert!(
        fixture.test.shown("dock.title.cue"),
        "a name tapping renames carries the rename's pencil"
    );
    fixture
        .test
        .snapshot("a_phones_bar_offers_its_files_name_to_rename");

    fixture.test.click("dock.title");
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_child_menu_picks()
            .into_iter()
            .map(|pick| (pick.child, pick.id))
            .collect::<Vec<_>>(),
        [(child, "editor.rename".to_owned())],
        "tapping the name runs the block's rename"
    );
}
