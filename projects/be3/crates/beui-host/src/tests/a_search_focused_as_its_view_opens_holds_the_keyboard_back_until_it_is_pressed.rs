use super::*;

#[test]
fn a_search_focused_as_its_view_opens_holds_the_keyboard_back_until_it_is_pressed() {
    let (document, [field]) = toolbar_of(|| {
        let value = create_signal(String::new());
        [view! {
            <beui::styled::TextInput value={value} focused=true keyboard_on_focus=false />
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let asks = |harness: &mut Harness| {
        let area = harness.frame(Vec::new()).main().window.requests.ime.clone();
        area.expect("the field takes text").keyboard.shown()
    };
    assert!(
        !asks(&mut harness),
        "nothing was pressed yet, by a finger or a mouse"
    );
    let at = harness.center(field);
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
    assert!(asks(&mut harness), "a tap on it asks for the keyboard");
}
