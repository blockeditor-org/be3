use accesskit::{Action, ActionRequest, Role, TreeId};

use super::*;
use crate::unstyled::TextWidget;

#[test]
fn a_tapped_block_widget_is_selected_and_opens_at_a_second_tap() {
    let _root = crate::reactive::RootScope::new();
    let opened = create_signal(Vec::new());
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
                block={move |_: TextBlockHandle| view! {
                    <Frame @node_ref=&block width=120.0 height=60.0 />
                }}
                on_widget_open={move |widget: usize| opened.update(|opened| opened.push(widget))}
            />
        }
    });
    let line = [6..11];
    let before = text.state.selection_ranges();
    let on_block = text.harness.rect(block.get()).center();

    text.harness.touch(TouchPhase::Start, on_block);
    assert_eq!(
        text.state.selection_ranges(),
        before,
        "a finger that lands may yet scroll"
    );
    text.harness.touch(TouchPhase::End, on_block);
    text.harness.frame(Vec::new());
    assert_eq!(text.state.selection_ranges(), line);
    assert_eq!(text.offers(), ["Open", "Copy", "Cut", "Paste"]);
    assert_eq!(text.handles(), [], "the block is what is selected");
    assert_eq!(text.keyboard(), Some(Keyboard::Held), "and not typed in");

    text.harness.touch(TouchPhase::Start, on_block);
    text.harness.touch(TouchPhase::End, on_block);
    text.harness.frame(Vec::new());
    assert_eq!(opened.get_untracked(), [0]);

    text.harness.advance(Duration::from_secs(1));
    text.harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(opened.get_untracked(), [0, 0]);
    assert_eq!(text.text(), "above\n[big]\nafter");

    let (id, figure) = {
        let document = text.harness.document();
        let view = document.accessibility_view().expect("it is described");
        let mut pending = vec![view.root()];
        let nodes = std::iter::from_fn(|| {
            let id = pending.pop()?;
            let node = view.get(&id)?;
            pending.extend(node.children());
            Some((id, node.clone()))
        });
        let mut figures = nodes.filter(|(_, node)| node.role() == Role::Figure);
        figures.next().expect("a screen reader is told of it")
    };
    assert_eq!(figure.label(), Some("Large"));
    assert_eq!(figure.is_selected(), Some(true));
    let click = ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: id,
        data: None,
    };
    text.harness.context().accessibility().action(click);
    text.harness.frame(Vec::new());
    assert_eq!(opened.get_untracked(), [0, 0, 0]);

    text.hold(on_block);
    assert_eq!(text.state.selection_ranges(), line);
    assert_eq!(text.offers(), ["Open", "Copy", "Cut", "Paste"]);
    text.harness.touch(TouchPhase::End, on_block);
    text.harness.advance(Duration::from_secs(1));

    let after = text.at(0, 10.0);
    text.tap(after);
    let keyboard = text.keyboard();
    assert!(
        matches!(keyboard, Some(Keyboard::Shown { .. })),
        "{keyboard:?}"
    );

    text.tap(on_block);
    text.harness.key(Key::Delete, Modifiers::NONE);
    assert_eq!(text.text(), "above\n\nafter");
}
