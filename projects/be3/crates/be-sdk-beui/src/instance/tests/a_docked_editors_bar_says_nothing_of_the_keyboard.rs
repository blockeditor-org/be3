use super::*;

/// The views of a docked editor's pages say how much the keyboard takes, and not those of its bars,
/// which the root also has laid out where no window shows them.
#[test]
fn a_docked_editors_bar_says_nothing_of_the_keyboard() {
    let mut session = barred_session();
    show_docked(&mut session, &[(View::MAIN, 0)], true);
    let takes = KEYBOARD.get().expect("the editor is built");
    let mut show = |shown: [(u64, f32); 2]| {
        let (main, main_request) = dock_screen(View::MAIN, 0, true);
        let (mut placements, mut requests) = (vec![main], vec![main_request]);
        for (screen, (tab, keyboard)) in (1..).zip(shown) {
            let (placement, mut request) = dock_screen(View::dock(ViewId(tab)), screen, true);
            request.insets.keyboard = keyboard;
            placements.push(placement);
            requests.push(request);
        }
        session.place(&placements, &requests);
        session.frame(&[ViewId::MAIN, ViewId(1), ViewId(3)]);
        takes.get_untracked()
    };
    assert_eq!(show([(1, 300.0), (3, 0.0)]), 300.0);
    assert_eq!(show([(1, 0.0), (3, 300.0)]), 0.0);
}
