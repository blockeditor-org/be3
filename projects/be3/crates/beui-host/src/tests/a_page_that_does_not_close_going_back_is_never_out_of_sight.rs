use super::*;
use std::time::Duration;

/// One whose owner keeps it shows again over the page it was left for, and one that back does not
/// close is a tab of its own beside it.
#[test]
fn a_page_that_does_not_close_going_back_is_never_out_of_sight() {
    const WIDE: Vec2 = Vec2::new(1000.0, 700.0);
    for (size, back) in [(WIDE, "dock.tabs.back"), (PHONE_VIEWPORT, "dock.back")] {
        let back_to = |page: &str| Some(format!("Back to {page}"));
        let mut stack = pages(size);
        stack.keeps.set(vec![12]);
        stack.over_the_files();
        stack.presses(back);
        let (_, asked, _) = stack.stands();
        assert_eq!(asked, [12], "its owner is asked");
        stack.harness.advance(Duration::from_secs(2));
        stack.harness.settle();
        let stood = (vec![12], vec![], back_to("Page 11"));
        assert_eq!(
            stack.stands(),
            stood,
            "it was not closed, so it shows again"
        );

        stack.keeps.set(Vec::new());
        stack.presses(back);
        stack.harness.advance(Duration::from_secs(2));
        stack.harness.settle();
        assert_eq!(stack.stands(), (vec![11], vec![12], back_to("Page 10")));
        drop(stack);

        let mut stack = pages(size);
        stack.stays.set(vec![12]);
        stack.over_the_files();
        stack.presses(back);
        stack.harness.advance(Duration::from_secs(2));
        stack.harness.settle();
        assert_eq!(stack.stands(), (vec![11], vec![], back_to("Page 10")));
        stack.change(|stack| stack.layout.show(&12));
        stack.harness.settle();
        assert_eq!(stack.stands().0, [12], "it is still open");
    }
}
