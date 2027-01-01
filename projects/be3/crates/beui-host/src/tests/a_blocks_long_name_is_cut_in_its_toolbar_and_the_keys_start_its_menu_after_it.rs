use super::*;
use crate::unstyled::TextWidget;

#[test]
fn a_blocks_long_name_is_cut_in_its_toolbar_and_the_keys_start_its_menu_after_it() {
    let _root = crate::reactive::RootScope::new();
    let block = NodeRef::new();
    let opened = create_signal(0);
    let text = "above\n[big]\nafter";
    let mut text = TouchedText::placed(text, move |state, area| {
        let widgets = vec![TextWidget {
            range: 6..11,
            label: "A name that goes on ".repeat(12),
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
                on_widget_open={move |_: usize| opened.set(opened.get_untracked() + 1)}
            />
        }
    });
    text.harness.resize(vec2(1200.0, 300.0));
    let on_block = text.harness.rect(block.get()).center();
    text.tap(on_block);
    // The toolbar is the first that holds it and is as high as two lines.
    let wide = {
        let document = text.harness.document();
        let open = find_text(document, text.root, "Open", Match::Exact);
        let mut around = std::iter::successors(open, |node| document.arena.parent(*node))
            .filter_map(|node| document.node_rect(node));
        let toolbar = around.find(|rect| rect.height() > 50.0);
        toolbar.expect("it is in a toolbar").width()
    };
    assert!(
        (300.0..=400.0).contains(&wide),
        "its toolbar is {wide} wide"
    );
    text.harness.key(Key::Escape, Modifiers::NONE);
    text.harness.settle();

    text.harness.key(Key::F10, Modifiers::SHIFT);
    text.harness.settle();
    text.harness.key(Key::Enter, Modifiers::NONE);
    text.harness.settle();
    assert_eq!(
        opened.get_untracked(),
        1,
        "it starts on what does something"
    );
}
