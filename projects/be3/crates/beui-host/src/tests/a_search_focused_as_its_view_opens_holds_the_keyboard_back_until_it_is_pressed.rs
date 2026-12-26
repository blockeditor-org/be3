use super::*;

#[test]
fn a_search_focused_as_its_view_opens_holds_the_keyboard_back_until_it_is_pressed() {
    let opened = || {
        let (document, [field]) = toolbar_of(|| {
            let value = create_signal(String::new());
            [view! {
                <beui::styled::TextInput value={value} focused=true keyboard_on_focus=false />
            }]
        });
        (Harness::new(document), field)
    };
    let (mut harness, field) = opened();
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

    let (mut harness, _) = opened();
    let tree = harness
        .frame(Vec::new())
        .accessibility_tree("Test", VIEWPORT);
    let (field, _) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == accesskit::Role::TextInput)
        .expect("the field is described");
    harness
        .context()
        .accessibility()
        .action(accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: *field,
            data: None,
        });
    assert!(
        asks(&mut harness),
        "a screen reader's click on it asks for the keyboard"
    );
}
