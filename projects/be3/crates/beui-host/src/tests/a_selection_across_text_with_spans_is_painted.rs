use super::*;
use crate::primitives::{Span, Text};
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_selection_across_text_with_spans_is_painted() {
    let _root = crate::reactive::RootScope::new();
    let text = NodeRef::new();
    let document = build_node(move || {
        view! {
            <SelectableText>
                <Text @node_ref=&text>
                    <Span color=Color32::WHITE>"colored "</Span>
                    <Span font={crate::FontId::proportional(14.0).weight(Weight::Bold)}>
                        "words"
                    </Span>
                </Text>
            </SelectableText>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let rect = harness.rect(text.get());
    harness.drag(
        pos2(rect.left() + 1.0, rect.center().y),
        pos2(rect.right() - 1.0, rect.center().y),
    );
    let output = harness.frame(Vec::new());

    let highlighted = output.main().shapes().iter().any(|shape| {
        matches!(shape, crate::native::Shape::Rect { color, stroke_width, .. }
            if *color == styled::Theme::DARK.selection && *stroke_width == 0.0)
    });
    assert!(
        highlighted,
        "the selection is painted behind text that has spans"
    );
}
