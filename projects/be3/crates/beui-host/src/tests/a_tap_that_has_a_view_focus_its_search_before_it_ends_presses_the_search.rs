use std::cell::Cell;

use super::*;

#[test]
fn a_tap_that_has_a_view_focus_its_search_before_it_ends_presses_the_search() {
    let shared = Rc::new(Cell::new(None));
    let kept = Rc::clone(&shared);
    let (document, [field]) = toolbar_of(move || {
        let focused = create_signal(false);
        kept.set(Some(focused));
        let value = create_signal(String::new());
        [view! {
            <beui::styled::TextInput value={value} focused keyboard_on_focus=false />
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let at = harness.center(field);
    harness.touch(TouchPhase::Start, at);
    let focused: Signal<bool> = shared.get().expect("the toolbar was built");
    focused.set(true);
    harness.frame(Vec::new());
    harness.touch(TouchPhase::End, at);
    let ime = harness.frame(Vec::new()).main().window.requests.ime.clone();
    assert!(ime.expect("the field takes text").keyboard.shown());
}
