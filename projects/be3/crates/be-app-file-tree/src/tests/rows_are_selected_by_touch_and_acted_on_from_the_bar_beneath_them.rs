use std::time::Duration;

use be_sdk_beui::beui::TouchPhase;
use be_sdk_beui::shell::Shell;
use be_sdk_beui::{BlockParent, Focus};

use super::*;

#[test]
fn rows_are_selected_by_touch_and_acted_on_from_the_bar_beneath_them() {
    let mut fixture = phone();
    containers_hold_blocks(&mut fixture);
    let names = ["Budget", "Notes", "Plan"];
    let files = [5, 6, 7].map(|id| {
        let name = names[id as usize - 5];
        named_block(id, PLAIN, MY_FILES, name)
    });
    let [first, second, third] = [0, 1, 2].map(|at: usize| files[at].id);
    my_files(&mut fixture, files.to_vec());
    fixture.settle();
    fixture.opened();
    let hold = |fixture: &mut Fixture, block: Uuid| {
        let at = across(fixture.row(block), 0.5);
        fixture.test.fingers(TouchPhase::Start, &[(1, at)]);
        fixture.test.advance(Duration::from_millis(500));
        fixture.test.fingers(TouchPhase::End, &[(1, at)]);
        fixture.settle();
    };
    let tap = |fixture: &mut Fixture, block: Uuid| {
        let at = across(fixture.row(block), 0.5);
        fixture.test.fingers(TouchPhase::Start, &[(1, at)]);
        fixture.test.fingers(TouchPhase::End, &[(1, at)]);
        fixture.settle();
    };
    let bar = "collection.selection.count";
    assert!(!fixture.test.shown(bar));

    hold(&mut fixture, first);
    tap(&mut fixture, third);
    assert!(fixture.says("2 selected"));
    assert!(!fixture.offers("Delete"), "a hold opens no menu");
    assert!(fixture.opened().is_empty(), "and a tap no file");
    fixture.test.settle();
    fixture
        .test
        .snapshot("rows_are_selected_by_touch_and_acted_on_from_the_bar_beneath_them");

    fixture.test.click("collection.selection.menu");
    fixture.settle();
    fixture.test.settle();
    assert!(!fixture.offers("Rename"), "it is the menu of them both");
    fixture.click_item("Delete");
    let deleted = |block: Uuid| {
        let command = BlockCommand::Delete {
            change: Uuid::nil(),
            block_type: PLAIN,
            source: BlockParent::Block(MY_FILES),
        };
        (block, command)
    };
    assert_eq!(fixture.asked(), [deleted(first), deleted(third)]);

    fixture.test.click("collection.selection.done");
    fixture.settle();
    assert!(!fixture.test.shown(bar));
    tap(&mut fixture, second);
    assert_eq!(fixture.opened(), [second], "a tap opens again");

    hold(&mut fixture, second);
    fixture.test.click("collection.selection.all");
    fixture.settle();
    assert!(fixture.says("3 selected"), "every file, but no heading");
    fixture.test.click("collection.selection.menu");
    fixture.settle();
    fixture.test.settle();
    fixture.click_item("Delete");
    assert_eq!(fixture.asked(), files.map(|file| deleted(file.id)));
    fixture
        .test
        .key(be_sdk_beui::beui::Key::Escape, Modifiers::NONE);
    fixture.settle();
    assert!(!fixture.test.shown(bar), "Escape stops too");

    hold(&mut fixture, first);
    tap(&mut fixture, third);
    assert!(fixture.says("2 selected"));
    Shell::of(fixture.test.editor()).report_focus(Focus {
        block_id: Some(second),
        ..Focus::default()
    });
    fixture.settle();
    assert!(!fixture.test.shown(bar), "as does another file opening");
}
