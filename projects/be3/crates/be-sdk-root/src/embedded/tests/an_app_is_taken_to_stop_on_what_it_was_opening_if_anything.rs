use super::*;

/// A board that takes too much memory as it opens is what stopped the app, not the texts shown
/// beside it for long, which open again together. Nothing opening, it may be any of them.
#[test]
fn an_app_is_taken_to_stop_on_what_it_was_opening_if_anything() {
    let open = [1, 2, 3].map(EditorInstanceId);
    let board = open[1];
    let taken = suspects(open.into_iter(), |editor| editor == board);
    assert_eq!(taken, [board]);
    assert_eq!(suspects(open.into_iter(), |_| false), open);
}
