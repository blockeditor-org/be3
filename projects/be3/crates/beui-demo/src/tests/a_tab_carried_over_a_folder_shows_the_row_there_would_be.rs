use super::*;

/// The row drawn for the drop names the folders above the one shown and has its Back, as the row
/// there is does.
#[test]
fn a_tab_carried_over_a_folder_shows_the_row_there_would_be() {
    let mut test = demo(WIDE);
    open(&mut test, Page::DockPages);
    for test_id in ["pages.folder.1", "pages.folder.3"] {
        test.click(test_id);
        test.settle();
    }
    let folder = test.rect_of("pages.folder.5");
    let grip = format!("dock.grip.joined:{}/letters", tab(Page::DockPages));
    test.down(&grip, beui::PointerButton::Primary);
    for step in [0.0, 1.0] {
        let over = folder.left_bottom() + vec2(40.0 + step, 90.0);
        test.frame(vec![Input::PointerMoved(over)]);
        test.settle();
    }
    test.snapshot("a_tab_carried_over_a_folder");
}
