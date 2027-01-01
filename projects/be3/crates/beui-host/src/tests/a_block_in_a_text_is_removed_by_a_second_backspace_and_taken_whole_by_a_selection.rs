use super::*;
use crate::unstyled::TextWidget;

#[test]
fn a_block_in_a_text_is_removed_by_a_second_backspace_and_taken_whole_by_a_selection() {
    let _root = crate::reactive::RootScope::new();
    let opened = create_signal(0);
    let block = NodeRef::new();
    const TEXT: &str = "above\n![big](here)\nafter";
    let open = || {
        TouchedText::placed(TEXT, move |state, area| {
            let widgets = create_memo(move || {
                state.content().track();
                let bytes = state.bytes();
                let at = bytes.windows(4).position(|window| window == b"here");
                let widget = at.map(|at| TextWidget {
                    range: at..at + 4,
                    label: "Large".to_owned(),
                    block: true,
                    ..TextWidget::default()
                });
                widget.into_iter().collect::<Vec<_>>()
            });
            view! {
                <styled::TextArea
                    @node_ref=&area
                    state={state}
                    widgets={widgets}
                    block={move |_: TextBlockHandle| view! {
                        <Frame @node_ref=&block width=120.0 height=60.0 />
                    }}
                    on_widget_open={move |_: usize| opened.update(|opened| *opened += 1)}
                />
            }
        })
    };
    let line = 6..18;
    let select = |text: &mut TouchedText, range: std::ops::Range<usize>| {
        let state = text.state;
        crate::native::with_reactive_scope(text.harness.document_mut(), || {
            state.select(range);
            state.focus();
        });
        text.harness.settle();
    };
    for (from, key, left) in [
        (19, Key::Backspace, "above\n\nafter"),
        (5, Key::Delete, "above\n\nafter"),
    ] {
        let mut text = open();
        select(&mut text, from..from);
        text.harness.key(key, Modifiers::NONE);
        assert_eq!(text.state.selection_ranges(), [line.clone()], "{key:?}");
        assert_eq!(text.text(), TEXT);
        text.harness.key(key, Modifiers::NONE);
        assert_eq!(text.text(), left);
    }

    let mut text = open();
    select(&mut text, 19..19);
    let backspace = ImeEvent::DeleteSurrounding {
        before: 1,
        after: 0,
    };
    text.harness.frame(vec![Input::Ime(backspace.clone())]);
    assert_eq!(text.state.selection_ranges(), [line.clone()], "a phone's");
    assert_eq!(text.text(), TEXT);
    text.harness.frame(vec![Input::Ime(backspace)]);
    assert_eq!(text.text(), "above\n\nafter");

    // A finger that slides on its space bar goes over the letters of the link.
    let mut text = open();
    select(&mut text, 19..19);
    let slid = ImeEvent::SetSelection {
        anchor: 15,
        focus: 15,
    };
    text.harness.frame(vec![Input::Ime(slid)]);
    assert_eq!(text.state.selection_ranges(), [line.clone()]);

    // With its newline, as Shift+Down from its start has it.
    select(&mut text, line.start..line.end + 1);
    text.harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!((opened.get_untracked(), text.text()), (1, TEXT.to_owned()));

    let on_block = text.harness.rect(block.get()).center();
    for (from, taken) in [(2, 2..line.end), (21, line.start..21)] {
        select(&mut text, from..from);
        text.harness.advance(Duration::from_secs(1));
        drag_with(&mut text.harness, on_block, on_block, Modifiers::SHIFT);
        assert_eq!(text.state.selection_ranges(), [taken]);
    }
    select(&mut text, 5..5);
    text.harness.key(Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!(text.state.selection_ranges(), [5..line.end]);
    text.harness.key(Key::ArrowLeft, Modifiers::SHIFT);
    assert_eq!(text.state.selection_ranges(), [5..line.start]);

    for (key, taken, back) in [
        (Key::ArrowLeft, 5..line.end, Key::ArrowRight),
        (Key::ArrowUp, 0..line.end, Key::ArrowDown),
        (Key::ArrowRight, line.start..19, Key::ArrowLeft),
        (Key::ArrowDown, line.start..19, Key::ArrowUp),
    ] {
        select(&mut text, line.clone());
        text.harness.key(key, Modifiers::SHIFT);
        assert_eq!(text.state.selection_ranges(), [taken], "{key:?}");
        text.harness.key(back, Modifiers::SHIFT);
        assert_eq!(text.state.selection_ranges(), [line.clone()], "{key:?}");
    }
}
