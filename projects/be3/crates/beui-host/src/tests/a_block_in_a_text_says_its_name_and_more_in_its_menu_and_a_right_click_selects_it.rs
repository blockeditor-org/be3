use accesskit::Role;

use super::*;
use crate::unstyled::TextWidget;

#[test]
fn a_block_in_a_text_says_its_name_and_more_in_its_menu_and_a_right_click_selects_it() {
    let _root = crate::reactive::RootScope::new();
    let block = NodeRef::new();
    let text = "above\n[big]\nafter";
    let mut text = TouchedText::placed(text, move |state, area| {
        let widgets = vec![TextWidget {
            range: 6..11,
            label: "Large".to_owned(),
            note: "In Recently Deleted".to_owned(),
            block: true,
            ..TextWidget::default()
        }];
        view! {
            <styled::TextArea
                @node_ref=&area
                state={state}
                widgets={widgets}
                block={move |_: TextBlockHandle| view! {
                    <Frame @node_ref=&block width=120.0 height=60.0 />
                }}
                on_widget_open={|_: usize| {}}
            />
        }
    });
    let says = |text: &TouchedText| {
        let document = text.harness.document();
        ["Large", "In Recently Deleted"]
            .map(|words| find_text(document, text.root, words, Match::Exact).is_some())
    };
    let right_click = |text: &mut TouchedText, pos: Pos2| {
        text.harness.frame(vec![Input::PointerMoved(pos)]);
        for pressed in [true, false] {
            let button = PointerButton::Secondary;
            text.harness.frame(vec![Input::PointerButton {
                pos,
                button,
                pressed,
            }]);
        }
        text.harness.frame(Vec::new());
    };
    let on_block = text.harness.rect(block.get()).center();
    assert_eq!(says(&text), [false; 2]);

    right_click(&mut text, on_block);
    assert_eq!(text.state.selection_ranges(), [6..11]);
    assert_eq!(text.offers(), ["Open", "Copy", "Cut", "Paste"]);
    assert_eq!(says(&text), [true; 2]);
    text.harness.key(Key::Escape, Modifiers::NONE);
    text.harness.settle();

    let figure = {
        let document = text.harness.document();
        let view = document.accessibility_view().expect("it is described");
        let mut pending = vec![view.root()];
        let mut nodes = std::iter::from_fn(|| {
            let node = view.get(&pending.pop()?)?;
            pending.extend(node.children());
            Some(node.clone())
        });
        nodes.find(|node| node.role() == Role::Figure)
    };
    let figure = figure.expect("a screen reader is told of it");
    assert_eq!(figure.label(), Some("Large"));
    assert_eq!(figure.description(), Some("In Recently Deleted"));

    // What is selected with it stays so.
    text.state.select(0..17);
    right_click(&mut text, on_block);
    assert_eq!(text.state.selection_ranges(), [0..17]);
    assert_eq!(says(&text), [false; 2]);
    text.harness.key(Key::Escape, Modifiers::NONE);
    text.harness.settle();

    text.tap(on_block);
    assert_eq!(text.state.selection_ranges(), [6..11]);
    assert_eq!(says(&text), [true; 2], "its toolbar says so to a finger");
}
