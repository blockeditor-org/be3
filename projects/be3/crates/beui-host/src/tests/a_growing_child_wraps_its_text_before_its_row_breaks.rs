use super::*;
use crate::primitives::*;
use crate::reactive::*;

const SENTENCE: &str = "a sentence far too long to sit on one line of this row beside its button";

#[test]
fn a_growing_child_wraps_its_text_before_its_row_breaks() {
    let _root = crate::reactive::RootScope::new();
    let (sentence, button) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <List direction=Direction::Horizontal wrap=true spacing=10.0>
                <ListItem grow=1.0 min=100.0>
                    <Text @node_ref=&sentence>{SENTENCE}</Text>
                </ListItem>
                <Frame @node_ref=&button width=40.0 height=20.0 />
            </List>
        }
    });
    let mut harness = Harness::sized(document, vec2(150.0, 300.0));
    harness.frame(Vec::new());
    let (text, beside) = (harness.rect(sentence.get()), harness.rect(button.get()));
    assert!(
        text.height() > 30.0,
        "the sentence takes several lines, got {text:?}"
    );
    assert_eq!(
        (beside.left(), beside.top()),
        (110.0, 0.0),
        "there is room for the least of the sentence beside the button"
    );

    harness.resize(vec2(140.0, 300.0));
    harness.frame(Vec::new());
    let (text, below) = (harness.rect(sentence.get()), harness.rect(button.get()));
    assert_eq!(
        (below.left(), below.top()),
        (0.0, text.bottom() + 10.0),
        "with less than that the button goes below the sentence"
    );
    assert!(
        text.width() > 100.0,
        "which then has the row to itself, got {text:?}"
    );
}
