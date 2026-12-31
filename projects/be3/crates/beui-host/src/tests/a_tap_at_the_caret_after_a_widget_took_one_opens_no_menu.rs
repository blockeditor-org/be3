use super::*;
use crate::unstyled::TextWidget;

#[test]
fn a_tap_at_the_caret_after_a_widget_took_one_opens_no_menu() {
    let _root = crate::reactive::RootScope::new();
    let block = NodeRef::new();
    let mut text = TouchedText::placed("above\n[big]\nafter", move |state, area| {
        let widgets = vec![TextWidget {
            range: 6..11,
            label: "Large".to_owned(),
            block: true,
            ..TextWidget::default()
        }];
        view! {
            <styled::TextArea
                @node_ref=&area
                state={state}
                widgets={widgets}
                block={move |_: usize| view! {
                    <Frame @node_ref=&block width=120.0 height=60.0 />
                }}
                on_widget_press={|widget: Option<usize>| widget.is_some()}
            />
        }
    });
    let caret = text.at(0, 0.0);
    text.tap(caret);
    let widget = text.harness.center(block.get());
    text.tap(widget);
    text.tap(caret);
    assert_eq!(text.offers(), [""; 0], "the person was in the widget");
    text.tap(caret);
    assert_eq!(text.offers(), ["Paste", "Select All"]);
}
