use super::*;
use crate::painter::Shape;
use crate::reactive::*;
use crate::styled::{self, Button};

#[test]
fn a_buttons_label_cut_short_starts_where_a_whole_one_does() {
    let _root = RootScope::new();
    let starts = [
        "Short",
        "A label that is far too long for the button it is on",
    ]
    .map(|label| {
        let document = build_node(move || {
            view! {
                <styled::Frame width={styled::Size::Custom(180.0)}>
                    <Button label />
                </styled::Frame>
            }
        });
        let mut harness = Harness::new(document);
        harness.frame(Vec::new());
        let output = harness.frame(Vec::new());
        (output.main().shapes().iter())
            .find_map(|shape| match shape {
                Shape::Text { origin, galley, .. } => Some(galley.line_rects(*origin)[0].left()),
                _ => None,
            })
            .expect("the label is drawn")
    });
    assert_eq!(starts[0], starts[1]);
}
