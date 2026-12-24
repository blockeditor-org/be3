use super::*;
use crate::testing::window;

#[test]
fn a_program_with_a_window_that_answers_is_not_ended() {
    let hung = RawWindow {
        responding: false,
        ..window(1, "Hung")
    };
    let hidden = RawWindow {
        visible: false,
        ..window(2, "A window nobody sees")
    };
    let another = (8, window(3, "Another program's"));
    let mut windows = vec![(7, hung), (7, hidden), another];
    assert!(!answers(7, &windows));

    windows.push((7, window(4, "On another of its threads")));
    assert!(answers(7, &windows));
}
