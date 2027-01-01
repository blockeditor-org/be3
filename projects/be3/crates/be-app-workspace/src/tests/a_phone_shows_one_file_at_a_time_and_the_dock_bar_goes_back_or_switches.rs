use be_sdk_beui::beui::{Key, KeyChord, Modifiers};
use be_sdk_beui::{ActionOf, BlockInfo, MenuAction, MenuEntry, TopBar, ViewState};

use super::*;

fn placed(fixture: &Fixture, id: Uuid) -> Option<be_sdk_beui::ChildPlacement> {
    fixture
        .test
        .children()
        .iter()
        .find(|placement| placement.content.block_id() == Some(id))
        .cloned()
}

fn top_bar(fixture: &Fixture, id: Uuid) -> Option<TopBar> {
    placed(fixture, id).map(|placement| placement.top_bar)
}

fn details(fixture: &mut Fixture, id: Uuid) {
    let child = placed(fixture, id).expect("the block is on show").child;
    fixture.test.child_details(child);
    fixture.settle();
}

fn tap(fixture: &mut Fixture, test_id: &str) {
    fixture.test.click(test_id);
    fixture.settle();
    fixture.test.settle();
}

#[test]
fn a_phone_shows_one_file_at_a_time_and_the_dock_bar_goes_back_or_switches() {
    let (mut fixture, first) = editor_sized(Some(Vec2::new(390.0, 800.0)));
    let second = Uuid::new_v4();

    assert_eq!(
        fixture.test.take_phone_layout_requests().last(),
        Some(&true),
        "the workspace tells the host it lays out as on a phone"
    );
    show(&mut fixture, first, None);
    assert_eq!(
        top_bar(&fixture, first),
        Some(TopBar::Hidden),
        "an opened block fills the phone and leaves its bar to the dock"
    );

    show(&mut fixture, second, None);
    assert_eq!(fixture.shown(), vec![second], "one file is shown at a time");

    tap(&mut fixture, "dock.back");
    fixture.test.settle();
    assert!(
        placed(&fixture, second).is_none(),
        "back closes the file opened from another"
    );
    assert_eq!(
        fixture.shown(),
        vec![first],
        "and shows the file it was opened from"
    );

    show(&mut fixture, second, None);
    tap(&mut fixture, "dock.switch");
    assert!(
        fixture.test.shown("dock.switcher.tab.1"),
        "the list of files is one of the open tabs"
    );
    fixture.test.settle();
    fixture
        .test
        .snapshot("a_phone_lists_its_open_files_to_switch_between");
    tap(&mut fixture, "dock.switcher.tab.2");
    assert_eq!(
        fixture.shown(),
        vec![first],
        "choosing a file shows that file"
    );
    assert_eq!(fixture.focused(), Some(first));
    fixture.test.settle();

    let switch = {
        let document = fixture.test.document();
        let node = document
            .find_test_id("dock.switch")
            .expect("the dock bar has its switch");
        document
            .node_rect(node)
            .expect("the switch is laid out beneath the switcher")
            .center()
    };
    fixture.test.click(switch);
    fixture.settle();
    fixture.test.settle();
    tap(&mut fixture, "dock.switcher.close.2");
    assert_eq!(
        fixture.shown(),
        vec![second],
        "closing the file on show moves to the one shown before it"
    );
    assert_eq!(fixture.open_tabs(), 0, "a phone draws no tab bars");
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();
    assert!(
        !fixture.test.shown("dock.switcher.tab.1"),
        "the back gesture closes the switcher"
    );
    assert_eq!(fixture.shown(), vec![second], "and leaves the file on show");

    tap(&mut fixture, "dock.menu");
    let document = fixture.test.document();
    let root = document.root().expect("the workspace has a root");
    assert!(
        find_text(&document, root, "Access", Match::Contains).is_some()
            && find_text(&document, root, "Rename", Match::Contains).is_none(),
        "before the block hands its menu over, the dock bar offers only the workspace's part of it"
    );
    drop(document);
    fixture.test.back();
    fixture.settle();
    let child = placed(&fixture, second)
        .expect("the block is on show")
        .child;
    fixture.test.report_children(|placement, status| {
        if placement.child == child {
            status.frame = ViewState {
                actions: vec![be_sdk_beui::be_sdk::Action {
                    id: "editor.rename".into(),
                    label: "Rename".into(),
                    glyph: "".into(),
                    enabled: true,
                    ..Default::default()
                }],
                menu: vec![MenuEntry::Action(MenuAction {
                    id: "editor.rename".into(),

                    ..MenuAction::default()
                })],
            };
        }
    });
    fixture.settle();
    tap(&mut fixture, "dock.menu");
    let document = fixture.test.document();
    let root = document.root().expect("the workspace has a root");
    let rename = find_text(&document, root, "Rename", Match::Contains)
        .expect("the dock's menu lists Rename");
    let at = document
        .node_rect(rename)
        .expect("the row is laid out")
        .center();
    drop(document);
    fixture.test.click(at);
    fixture.settle();
    assert_eq!(
        fixture
            .test
            .take_child_runs()
            .into_iter()
            .map(|run| (run.of, run.id))
            .collect::<Vec<_>>(),
        [(ActionOf::Child(child), "editor.rename".to_owned())],
        "the dock bar's menu is the block's own, and picking from it reaches the block"
    );

    let info = BlockInfo::new(second, SHOWN_TYPE, BlockParent::Unfiled);
    fixture.test.store().add_block(info);
    let go_to = KeyChord::new(Key::K, Modifiers::CTRL);
    assert!(fixture.test.intercepted_keys().contains(&go_to));
    details(&mut fixture, second);
    assert!(
        !fixture.test.intercepted_keys().contains(&go_to),
        "the picker stays shut under a sheet"
    );
    assert!(fixture.test.shown("workspace.details.rename"));
    fixture.test.settle();
    fixture
        .test
        .snapshot("a_phone_shows_a_files_details_in_a_sheet");
}
