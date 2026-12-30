use super::*;
use std::time::Duration;

const WIDE: Vec2 = Vec2::new(1000.0, 700.0);

#[test]
fn a_page_gone_back_from_closes_however_late_and_one_back_leaves_open_stands_beside() {
    for (size, back) in [(WIDE, "dock.tabs.back"), (PHONE_VIEWPORT, "dock.back")] {
        let back_to = |page: &str| Some(format!("Back to {page}"));
        let wait = |stack: &mut Stack| {
            stack.harness.advance(Duration::from_secs(2));
            stack.harness.settle();
        };
        let mut stack = pages(size);
        stack.late.set(vec![11, 12]);
        stack.over_the_files();
        stack.presses(back);
        assert_eq!(stack.stands(), (vec![11], vec![12], back_to("Page 10")));
        wait(&mut stack);
        stack.presses(back);
        assert_eq!(stack.stands(), (vec![10], vec![11], back_to("Files")));
        wait(&mut stack);
        stack.closes(12);
        stack.opens_in.set(Some(dock::DockOpensIn::Over(10)));
        stack.change(|stack| stack.open.update(|open| open.push(12)));
        stack.harness.settle();
        let opened = (vec![12], vec![], back_to("Page 10"));
        assert_eq!(stack.stands(), opened);
        stack.closes(11);
        assert_eq!(stack.stands(), opened, "the page opened meanwhile shows");
        drop(stack);

        let mut stack = pages(size);
        stack.stays.set(vec![12]);
        stack.over_the_files();
        stack.presses(back);
        assert_eq!(stack.stands(), (vec![11], vec![], back_to("Page 10")));
        stack.change(|stack| stack.layout.show(&12));
        stack.harness.settle();
        assert_eq!(stack.stands().0, [12], "it is still open");
    }
}
