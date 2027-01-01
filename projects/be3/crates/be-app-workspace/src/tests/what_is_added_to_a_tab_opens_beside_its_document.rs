use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, ChildContent, PickPurpose, PickedBlock, SearchLocation};

use super::*;

/// The picker placed last, as what it was asked says.
fn asked(fixture: &Fixture) -> PickPurpose {
    let placed = fixture.test.placed_picker().expect("the picker is open");
    match placed.content {
        ChildContent::Picker { filter, .. } => filter.purpose,
        _ => unreachable!("placed_picker finds only a picker"),
    }
}

/// Add asks where to go, starting from what was shown lately and the document shown, and what is
/// chosen is one more document of the tab. Ctrl+K asks the same, and goes to one open where it is.
#[test]
fn what_is_added_to_a_tab_opens_beside_its_document() {
    let (mut fixture, _) = profiled_sized(Some(Vec2::new(390.0, 800.0)), None);
    let places = places(&mut fixture);
    show(&mut fixture, places.budget, None);
    let choose = |fixture: &mut Fixture, block: Uuid, at: Option<SearchLocation>| {
        fixture.test.answer_picker(Ok(Some(PickedBlock {
            block_id: block,
            block_type: SHOWN_TYPE,
            linked: true,
            name: Some("Chosen".to_owned()),
            placed: None,
            at,
        })));
        fixture.settle();
        fixture.test.settle();
    };
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    fixture
        .test
        .snapshot("a_phones_switcher_offers_to_add_to_the_tab");
    fixture.test.click("dock.switcher.add");
    fixture.settle();
    let place = BlockParent::Block(places.budget);
    let recent = Vec::new();
    assert_eq!(
        asked(&fixture),
        PickPurpose::GoTo { place, recent },
        "the one shown is left out"
    );
    choose(&mut fixture, places.minutes, None);
    assert_eq!(fixture.shown(), vec![places.minutes]);
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    assert!(
        fixture.says("This tab") && !fixture.says("Other tabs"),
        "both are documents of the one tab"
    );
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();

    fixture.test.key(Key::K, Modifiers::CTRL);
    fixture.settle();
    let place = BlockParent::Block(places.minutes);
    let recent = vec![places.budget];
    assert_eq!(asked(&fixture), PickPurpose::GoTo { place, recent });
    choose(&mut fixture, places.budget, None);
    assert_eq!(fixture.shown(), vec![places.budget]);

    // One found by its words is asked of the host, once: it is the host that has them found.
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    fixture.test.click("dock.switcher.add");
    fixture.settle();
    fixture.test.take_opens();
    let at = SearchLocation {
        key: "0".to_owned(),
        text: "words".to_owned(),
    };
    choose(&mut fixture, places.q4, Some(at.clone()));
    let opens = fixture.test.take_opens();
    let [open] = opens.as_slice() else {
        panic!("one request, not {opens:?}");
    };
    assert_eq!((open.block_id, open.at.as_ref()), (places.q4, Some(&at)));
    assert_eq!(open.from, Some(child_of(&fixture, places.budget)));
    assert_eq!(
        fixture.shown(),
        vec![places.budget],
        "nothing opens before the host says so"
    );
    let show = be_sdk_beui::ShowRequest::Block(open.clone());
    fixture.host.request(be_sdk_beui::ShellRequest::Show(show));
    fixture.settle();
    fixture.test.settle();
    assert_eq!(fixture.shown(), vec![places.q4]);
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    assert!(
        fixture.says("This tab") && !fixture.says("Other tabs"),
        "it is one more document of the tab"
    );
}
