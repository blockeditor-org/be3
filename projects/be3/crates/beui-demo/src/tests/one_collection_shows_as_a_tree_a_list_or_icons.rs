use super::*;

/// What is selected is the collection's, so it stays as its arrangement changes; the arrows and a
/// paste are heard in either.
#[test]
fn one_collection_shows_as_a_tree_a_list_or_icons() {
    // Tall enough to show the sample without scrolling the page.
    let mut test = alone(Vec2::new(1100.0, 1100.0), Page::Tree);
    test.frame(Vec::new());
    reveal(&mut test, "demo.disk.15.row");
    test.frame(Vec::new());

    test.click("demo.disk.0.row");
    test.frame(Vec::new());
    test.snapshot("a_collection_as_a_tree");
    test.click("demo.disk.list");
    test.settle();
    test.click("demo.disk.4");
    press_key(&mut test, beui::Key::ArrowDown);
    test.settle();
    test.snapshot("a_collection_as_a_list");
    test.click("demo.disk.groups");
    test.settle();
    test.click("demo.disk.6");
    test.snapshot("a_collection_as_rows_under_headers");
    press_key(&mut test, beui::Key::ArrowLeft);
    press_key(&mut test, beui::Key::ArrowLeft);
    test.settle();
    assert!(
        !test.shown("demo.disk.6"),
        "Left goes to the row's header, and folds it"
    );
    press_key(&mut test, beui::Key::ArrowRight);
    test.click("demo.disk.list");
    test.settle();
    test.click("demo.disk.0");
    test.click("demo.disk.small");
    test.settle();
    test.snapshot("a_collection_as_small_icons");
    assert!(
        !test.shown("demo.disk.5.row"),
        "the icons are the top level alone"
    );

    test.click("demo.disk.0.row");
    press_key(&mut test, beui::Key::ArrowRight);
    test.frame(vec![beui::Input::Paste(beui::ClipItem::text("a note"))]);
    assert_eq!(
        test.label("demo.disk.status"),
        "Pasted \u{201c}a note\u{201d} on Music",
        "the arrows move along the tiles, and a paste goes to the one they reach"
    );

    press_key(&mut test, beui::Key::F2);
    test.click("demo.disk.large");
    test.settle();
    assert!(
        !test.shown("demo.disk.1.rename"),
        "pressing elsewhere ends a rename"
    );
    test.click("demo.disk.1.row");
    press_key(&mut test, beui::Key::F2);
    test.settle();
    test.snapshot("a_large_icon_being_renamed");
    test.frame(vec![beui::Input::Text("Songs".to_owned())]);
    press_key(&mut test, beui::Key::Enter);
    test.click("demo.disk.tree");
    test.settle();
    assert!(test.shown("demo.disk.1.row"));
    test.snapshot("a_collection_back_as_a_tree_renamed");
}
