use super::*;

#[test]
fn a_page_takes_no_press_while_it_is_covered() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    stack.slides();
    stack.harness.click(Pos2::ZERO + VIEWPORT / 2.0);
    assert_eq!(
        stack.pressed.get_untracked(),
        0,
        "nobody sees what it holds"
    );
    stack.change(|stack| stack.whole.update(|whole| whole.push(2)));
    stack.harness.click(Pos2::ZERO + VIEWPORT / 2.0);
    assert_eq!(stack.pressed.get_untracked(), 1);
}
