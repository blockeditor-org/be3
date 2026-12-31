use super::*;

#[test]
fn a_finger_held_on_a_widget_in_a_text_opens_the_menu_over_it() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::placed("see [a] here", |state, area| {
        let widgets = vec![crate::unstyled::TextWidget {
            range: 4..7,
            label: "Inline".to_owned(),
            ..Default::default()
        }];
        view! {
            <styled::TextArea @node_ref=&area state={state} widgets={widgets} />
        }
    });
    let mut at = text.at(0, 0.0);
    let widget = [4, 7].map(|byte| text_caret(&mut text.harness, text.state, byte));
    at.x = (widget[0].left() + widget[1].left()) / 2.0;
    text.hold(at);
    assert_eq!(text.state.selection_ranges(), [4..7]);
    let offers = ["Copy", "Cut", "Paste", "Select All"];
    assert_eq!(text.offers(), offers, "at once, as nothing grows by it");
    text.harness.touch(TouchPhase::End, at);
    assert_eq!(text.offers(), offers);
}
