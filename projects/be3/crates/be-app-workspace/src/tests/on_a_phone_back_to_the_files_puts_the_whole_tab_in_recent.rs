use super::*;

#[test]
fn on_a_phone_back_to_the_files_puts_the_whole_tab_in_recent() {
    let phone = Vec2::new(390.0, 800.0);
    let (mut fixture, _) = profiled_sized(Some(phone), None);
    let places = places(&mut fixture);
    show(&mut fixture, places.minutes, None);
    follow(&mut fixture, places.minutes, places.budget);
    assert_eq!(fixture.shown(), vec![places.budget]);
    for _ in 0..2 {
        fixture.test.click("dock.back");
        fixture.settle();
        fixture.test.settle();
    }
    assert!(
        !fixture.shown().contains(&places.minutes),
        "the files are shown"
    );
    assert_eq!(recent(&mut fixture), [vec![places.minutes, places.budget]]);

    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    assert!(fixture.says("Closed"));
    assert!(fixture.says("Minutes +1"));
    fixture
        .test
        .snapshot("on_a_phone_back_to_the_files_puts_the_whole_tab_in_recent");
    fixture.click_text("Minutes +1");
    fixture.test.settle();
    assert_eq!(fixture.shown(), vec![places.minutes]);
    let kept = profile(&mut fixture);
    assert_eq!(
        kept.stored(SavedLayout::ID)
            .expect("saved")
            .references()
            .len(),
        2,
        "both its documents are open again"
    );
    fixture.test.click("dock.back");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(
        recent(&mut fixture),
        [vec![places.minutes, places.budget]],
        "and back closes them again"
    );
}
