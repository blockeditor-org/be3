use super::*;
use crate::ClipItem;
use crate::clipboard::formats;
use crate::primitives::*;
use crate::reactive::*;

/// A focus that types is the nearest listener for plain text: a field inside a listener that
/// takes text (and blocks) types the text pasted into it, and only what it does not take goes
/// further out.
#[test]
fn a_text_field_inside_a_paste_listener_keeps_the_text_pasted_into_it() {
    let _root = crate::reactive::RootScope::new();
    let typed = create_signal(Vec::<String>::new());
    let outer = create_signal(Vec::<String>::new());
    let document = build_node(move || {
        let around = NodeRef::new();
        on_paste(
            around,
            vec![formats::BLOCKS.to_owned(), formats::TEXT.to_owned()],
            move |paste: ClipItem| outer.update(|outer| outer.push(paste.format)),
        );
        view! {
            <Frame @node_ref=&around>
                <Interactive
                    focusable=true
                    ime=true
                    on_text={move |text: String| typed.update(|typed| typed.push(text))}
                >
                    <Frame width=100.0 height=100.0 />
                </Interactive>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.click(pos2(50.0, 50.0));
    let output = harness.frame(pressed_with(Key::V, Modifiers::CTRL));
    assert_eq!(
        output.main().window.requests.pastes,
        [formats::TEXT, formats::BLOCKS],
        "the field's text first, then what the listener around it takes"
    );
    harness.frame(vec![
        Input::Paste(ClipItem::text("words")),
        Input::Paste(ClipItem::new(formats::BLOCKS.to_owned(), vec![1])),
    ]);
    assert_eq!(
        typed.get_untracked(),
        ["words"],
        "the field types the text pasted into it"
    );
    assert_eq!(
        outer.get_untracked(),
        [formats::BLOCKS.to_owned()],
        "and the listener around it hears only the blocks"
    );
}
