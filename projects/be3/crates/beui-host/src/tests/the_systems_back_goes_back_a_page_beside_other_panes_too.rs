use super::*;

#[test]
fn the_systems_back_goes_back_a_page_beside_other_panes_too() {
    let mut stack = pages(Vec2::new(1000.0, 700.0));
    stack.over_the_files();
    let back_to = |page: &str| Some(format!("Back to {page}"));
    for (shown, closed, back) in [
        (11, 12, back_to("Page 10")),
        (10, 11, back_to("Files")),
        (FILES, 10, None),
    ] {
        stack.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
        stack.harness.settle();
        assert_eq!(stack.stands(), (vec![shown], vec![closed], back));
    }
}
