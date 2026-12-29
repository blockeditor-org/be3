use super::*;

/// The minutes and the budget, which a link in them opened, were closed as one tab.
#[test]
fn a_deleted_document_leaves_the_closed_tabs() {
    let phone = Vec2::new(390.0, 800.0);
    let (mut fixture, _) = profiled_sized(Some(phone), None);
    let places = places(&mut fixture);
    show(&mut fixture, places.minutes, None);
    follow(&mut fixture, places.minutes, places.budget);
    let views = [places.minutes, places.budget].map(|block| view_of(&mut fixture, block));
    for _ in 0..2 {
        fixture.test.click("dock.back");
        fixture.settle();
        fixture.test.settle();
    }
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    assert!(fixture.says("Minutes +1"));

    let store = fixture.test.store();
    let delete = |block| {
        let mut info = store.block(block).expect("it is there");
        info.deleted = true;
        store.add_block(info);
    };
    delete(places.budget);
    fixture.settle();
    fixture.test.settle();
    assert!(!fixture.says("Minutes +1"));
    assert!(
        fixture.says("Minutes"),
        "the tab is that of what is left in it"
    );
    fixture.click_text("Minutes");
    fixture.test.settle();
    assert_eq!(fixture.shown(), vec![places.minutes]);
    let open = kept_recent(&mut fixture).open;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].documents.len(), 1, "and opens without the deleted");

    fixture.test.click("dock.back");
    fixture.settle();
    fixture.test.settle();
    delete(places.minutes);
    fixture.test.click("dock.switch");
    fixture.settle();
    fixture.test.settle();
    assert!(!fixture.says("Closed"), "with none left, no tab is listed");
    for view in views {
        show(&mut fixture, view, Some(SESSION));
        assert!(
            kept_recent(&mut fixture).open.is_empty(),
            "and asked for, none opens"
        );
    }
}
