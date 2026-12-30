use be_sdk_beui::HistoryRequest;

use super::*;
use be_sdk_beui::beui::dock::TabId;

fn back(fixture: &mut Fixture) {
    fixture.test.click("dock.back");
    fixture.settle();
    fixture.test.settle();
}

fn pick(fixture: &mut Fixture, tab: u64) {
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    fixture.test.click(format!("dock.switcher.tab.{tab}"));
    fixture.settle();
    fixture.test.settle();
}

/// The files are the first tab, and the documents come after it in the order they are opened.
#[test]
fn on_a_phone_back_goes_to_what_opened_a_page() {
    let (mut fixture, first) = editor_sized(Some(Vec2::new(390.0, 800.0)));
    let second = Uuid::new_v4();
    show(&mut fixture, first, None);
    pick(&mut fixture, 1);
    show(&mut fixture, second, None);
    pick(&mut fixture, 2);
    assert_eq!(fixture.shown(), vec![first]);

    show(&mut fixture, second, None);
    fixture.test.settle();
    assert_eq!(fixture.shown(), vec![second]);
    back(&mut fixture);
    assert_eq!(
        fixture.shown(),
        vec![first],
        "a link to a document already open goes back to where the link was"
    );

    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::History(HistoryRequest {
            block_id: first,
            commit: None,
            from: None,
        }),
    ));
    fixture.settle();
    fixture.test.settle();
    assert!(fixture.shown().is_empty(), "its history is a page over it");
    back(&mut fixture);
    assert_eq!(
        fixture.shown(),
        vec![first],
        "its history goes back to the document whose notice opened it"
    );

    let history = crate::revisions::history_tab(TabId::new(2)).value();
    fixture.test.click("dock.switch");
    fixture.test.settle();
    let listed =
        |fixture: &Fixture, tab: u64| fixture.test.shown(&format!("dock.switcher.tab.{tab}"));
    assert!(listed(&fixture, 2));
    assert!(
        !listed(&fixture, history),
        "it closed, as back closes what it leaves"
    );
    fixture.test.click("dock.switcher.tab.2");
    fixture.settle();
    fixture.test.settle();
    back(&mut fixture);
    assert!(fixture.shown().is_empty());
    assert!(
        !fixture.test.shown("dock.back"),
        "the document goes back to the files, and they are under everything"
    );
}
