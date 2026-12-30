use super::*;
use beui_host::native::testing::Target;

const NARROW_PANE: f32 = 340.0;

#[test]
fn a_folder_opened_over_another_shows_its_path_where_its_row_has_room() {
    let mut test = demo(WIDE);
    open(&mut test, Page::DockPages);
    let row = format!("dock.joined:{}/folders", tab(Page::DockPages));
    let click = |test: &mut DocumentTest, test_id: &str| {
        test.click(test_id);
        test.settle();
    };
    click(&mut test, "pages.link");
    click(&mut test, "pages.folder.5");
    assert!(test.shown(&format!("{row}.place.2")));
    test.snapshot("a_folder_over_another_in_a_roomy_pane");

    // One it is in and did not come from opens over it as well.
    click(&mut test, &format!("{row}.place.1"));
    assert!(test.shown("pages.folder.3"));
    click(&mut test, &format!("{row}.back"));
    assert!(!test.shown("pages.folder.3"));

    let splitter = format!("dock.splitter.joined:{}/pages", tab(Page::DockPages));
    let from = test.rect_of(&splitter).center();
    let left = test.rect_of(&format!("{row}.back")).left();
    test.drag(
        Target::point(from),
        Target::point(pos2(left + NARROW_PANE, from.y)),
    );
    test.settle();
    assert!(!test.shown(&format!("{row}.place.2")));
    assert!(test.shown(&format!("{row}.back")));
    test.snapshot("a_folder_over_another_in_a_narrow_pane");
}
