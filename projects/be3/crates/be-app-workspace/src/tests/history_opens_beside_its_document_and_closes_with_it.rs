use super::*;
use be_sdk_beui::HistoryRequest;

const TITLE: &str = "Revision history";

/// Two documents wide: the first's history opens beside it and stays with it, moves to the
/// second's tab when asked there, and closes with that; and one asked for of a block no tab shows
/// opens the block with its history beside it.
#[test]
fn history_opens_beside_its_document_and_closes_with_it() {
    let (mut fixture, first) = profiled_sized(Some(Vec2::new(1100.0, 720.0)), None);
    let second = Uuid::new_v4();
    show(&mut fixture, first, None);
    fixture.show_history();
    assert!(fixture.says(TITLE) && fixture.shown().contains(&first));
    fixture.test.snapshot("history_opens_beside_its_document");

    let layout = profile(&mut fixture).stored(SavedLayout::ID).cloned();
    let (mut reopened, _) = profiled_sized(Some(Vec2::new(1100.0, 720.0)), layout);
    reopened.settle();
    assert!(!reopened.says(TITLE), "a restart does not show it");
    assert_eq!(reopened.open_tabs(), 1);
    assert!(reopened.shown().contains(&first), "its document shows");

    show(&mut fixture, second, None);
    assert!(!fixture.says(TITLE), "it stays with its own document");
    show(&mut fixture, first, None);
    assert!(fixture.says(TITLE));

    show(&mut fixture, second, None);
    fixture.show_history();
    assert!(fixture.says(TITLE) && fixture.shown().contains(&second));
    show(&mut fixture, first, None);
    assert!(!fixture.says(TITLE), "there is one, and it moved");

    show(&mut fixture, second, None);
    let tab = fixture.test.editor().focused().current().block_id;
    assert_eq!(tab, Some(second));
    fixture.test.click("dock.tab.3.close");
    fixture.settle();
    fixture.test.settle();
    assert!(!fixture.says(TITLE), "it closed with its document");
    assert_eq!(fixture.shown().last(), Some(&first));

    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::History(HistoryRequest {
            block_id: second,
            commit: None,
            from: None,
        }),
    ));
    fixture.settle();
    fixture.test.settle();
    assert!(fixture.says(TITLE) && fixture.shown().contains(&second));
}
