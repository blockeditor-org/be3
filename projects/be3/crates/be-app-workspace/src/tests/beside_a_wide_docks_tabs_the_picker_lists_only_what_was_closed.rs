use be_sdk_beui::ChildContent;
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

/// What the picker Ctrl+K opens is given as shown lately.
fn lately(fixture: &mut Fixture) -> Vec<Uuid> {
    fixture.test.key(Key::K, Modifiers::CTRL);
    fixture.settle();
    let placed = fixture.test.placed_picker().expect("the picker is open");
    let ChildContent::Picker { filter, .. } = placed.content else {
        unreachable!("placed_picker finds only a picker")
    };
    fixture.test.answer_picker(Ok(None));
    fixture.settle();
    match filter.purpose {
        be_sdk_beui::PickPurpose::GoTo { recent, .. } => recent,
        other => panic!("it goes to a file, not {other:?}"),
    }
}

#[test]
fn beside_a_wide_docks_tabs_the_picker_lists_only_what_was_closed() {
    let (mut fixture, _) = profiled(None);
    let places = places(&mut fixture);
    show(&mut fixture, places.budget, None);
    show(&mut fixture, places.minutes, None);
    assert_eq!(
        lately(&mut fixture),
        Vec::<Uuid>::new(),
        "the tabs show what is open"
    );
    close_tab(&mut fixture, "3");
    assert_eq!(lately(&mut fixture), vec![places.minutes]);
}
