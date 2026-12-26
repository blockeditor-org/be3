use super::*;

/// A sheet opened from a field typed into takes its keyboard, which comes back up with the focus;
/// one opened while the keyboard was held back leaves it so.
#[test]
fn a_layer_that_gives_the_focus_back_opens_the_keyboard_the_field_had_up() {
    for tapped in [true, false] {
        let open = Rc::new(std::cell::Cell::new(None::<Signal<bool>>));
        let held = open.clone();
        let (document, [field]) = toolbar_of(move || {
            let value = create_signal(String::new());
            let shown = create_signal(false);
            held.set(Some(shown));
            [view! {
                <List spacing=4.0>
                    <beui::styled::TextInput value={value} focused=true keyboard_on_focus=false />
                    <Dialog open={shown} title="Over it">
                        <Button label="Inside" on_click={|| {}} />
                    </Dialog>
                </List>
            }]
        });
        let mut harness = Harness::new(document);
        let asks = |harness: &mut Harness| {
            let area = harness.frame(Vec::new()).main().window.requests.ime.clone();
            area.map(|area| area.keyboard.shown())
        };
        assert_eq!(asks(&mut harness), Some(false));
        if tapped {
            let at = harness.center(field);
            harness.touch(TouchPhase::Start, at);
            harness.touch(TouchPhase::End, at);
            assert_eq!(asks(&mut harness), Some(true));
        }
        let shown = open.get().expect("the view was built");
        shown.set(true);
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        assert_eq!(asks(&mut harness), None, "the dialog has the focus");
        shown.set(false);
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        assert_eq!(asks(&mut harness), Some(tapped));
    }
}
