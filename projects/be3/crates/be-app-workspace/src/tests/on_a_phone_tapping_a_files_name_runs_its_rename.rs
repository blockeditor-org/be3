use be_sdk_beui::{ActionOf, InteractionMode, MenuAction, MenuEntry, MenuPin, ViewState};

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
            status.frame = ViewState {
                actions: vec![be_sdk_beui::be_sdk::Action {
                    id: "editor.rename".into(),
                    label: "Rename".into(),
                    glyph: "pencil-line".into(),
                    enabled: true,
                    ..Default::default()
                }],
                menu: vec![MenuEntry::Action(MenuAction {
                    id: "editor.rename".into(),
                    pin: MenuPin::Title,
                    ..MenuAction::default()
                })],
            };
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
            .take_child_runs()
            .into_iter()
            .map(|run| (run.of, run.id))
            .collect::<Vec<_>>(),
        [(ActionOf::Child(child), "editor.rename".to_owned())],
        "tapping the name runs the block's rename"
    );
}
