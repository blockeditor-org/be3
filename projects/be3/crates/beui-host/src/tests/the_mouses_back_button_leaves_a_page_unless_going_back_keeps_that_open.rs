use super::*;

/// Such as a browser's window, which goes back in itself: opened from a page it hears the button,
/// and a page opened from it goes back to it.
#[test]
fn the_mouses_back_button_leaves_a_page_unless_going_back_keeps_that_open() {
    for size in [Vec2::new(1000.0, 700.0), PHONE_VIEWPORT] {
        let back_to = |page: &str| Some(format!("Back to {page}"));
        let mut stack = pages(size);
        stack.stays.set(vec![11]);
        stack.over_the_files();
        stack.back_button(12);
        let program = (vec![11], vec![12], back_to("Page 10"));
        assert_eq!(stack.stands(), program);
        stack.back_button(11);
        let still = (vec![11], vec![], back_to("Page 10"));
        assert_eq!(stack.stands(), still, "it is the program's");
    }
}
