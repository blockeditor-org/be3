use super::*;
use beui_host::native::testing::Target;

const NARROW_PANE: f32 = 380.0;
const NARROWER_PANE: f32 = 270.0;

/// The path is in the folder's own tab while that is shown, and folds from its left before any tab
/// gives up its name. A press on one of its names goes there, and carries nothing.
#[test]
fn a_folder_opened_over_another_shows_its_path_where_its_row_has_room() {
    let mut test = demo(WIDE);
    open(&mut test, Page::DockPages);
    let pages = tab(Page::DockPages);
    let row = format!("dock.joined:{pages}/folders");
    let click = |test: &mut DocumentTest, test_id: &str| {
        test.click(test_id);
        test.settle();
    };
    let named = |test: &DocumentTest| {
        let named = (0..3).filter(|at| test.shown(&format!("{row}.place.{at}")));
        named.collect::<Vec<_>>()
    };
    click(&mut test, "pages.link");
    click(&mut test, "pages.folder.5");
    assert_eq!(named(&test), [1, 2]);
    test.snapshot("a_folder_over_another_in_a_roomy_pane");

    test.click(Target::text("Budget"));
    test.settle();
    assert_eq!(named(&test), [0; 0], "a tab not shown has its name only");
    test.snapshot("a_folder_whose_tab_is_not_shown");
    test.click(Target::text("Trip"));
    test.settle();

    // One it is in and did not come from opens over it as well.
    let place = test.rect_of(&format!("{row}.place.1")).center();
    let away = Target::point(place + vec2(0.0, 300.0));
    test.drag(Target::point(place), away);
    test.settle();
    assert!(!test.shown("pages.folder.3"), "it carries no tab");
    click(&mut test, &format!("{row}.place.1"));
    assert!(test.shown("pages.folder.3"));
    click(&mut test, &format!("{row}.back"));
    assert!(!test.shown("pages.folder.3"));

    let drag_to = |test: &mut DocumentTest, width: f32| {
        let splitter = format!("dock.splitter.joined:{pages}/pages");
        let from = test.rect_of(&splitter).center();
        let left = test.rect_of(&format!("{row}.back")).left();
        let to = pos2(left + width, from.y);
        test.drag(Target::point(from), Target::point(to));
        test.settle();
    };
    drag_to(&mut test, NARROW_PANE);
    assert_eq!(named(&test), [2], "the others are in the menu");
    test.snapshot("a_folder_over_another_in_a_narrow_pane");
    drag_to(&mut test, NARROWER_PANE);
    assert_eq!(named(&test), [0; 0]);
    assert!(test.shown(&format!("{row}.back")));
    test.snapshot("a_folder_over_another_in_a_narrower_pane");
}
