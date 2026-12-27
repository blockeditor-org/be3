use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_caret_handle_at_either_edge_of_a_field_is_drawn_whole_while_its_caret_shows() {
    let _root = crate::reactive::RootScope::new();
    let input = NodeRef::new();
    let (document, [_sized]) = toolbar_of(move || {
        [view! {
            <Frame width=80.0>
                <TextInput @node_ref=&input value="a value that is much wider than the field" />
            </Frame>
        }]
    });
    let input = input.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let api = harness.document().api::<unstyled::TextInputApi>(input);
    let (text, area) = (api.text(), api.area());
    let field = harness.rect(area);
    let (left, y) = (harness.rect(text).left(), field.center().y);
    let right = field.right() - (left - field.left());

    for x in [left + 1.0, right - 1.0] {
        let at = pos2(x, y);
        harness.touch(TouchPhase::Start, at);
        harness.touch(TouchPhase::End, at);
        harness.advance(Duration::from_secs(1));
        let output = harness.frame(Vec::new());
        let center = text_handles(&mut harness, area)[0];
        let shapes = output.main().shapes();
        let drawn: Vec<(Rect, Rect)> = shapes
            .iter()
            .filter_map(|shape| match shape {
                crate::native::Shape::Rect { rect, clip, .. }
                    if rect.size() == Vec2::splat(beui::HANDLE_RADIUS * 2.0) =>
                {
                    Some((*rect, *clip))
                }
                _ => None,
            })
            .collect();
        let [(handle, clip)] = drawn[..] else {
            panic!("one handle is drawn, not {drawn:?}");
        };
        assert!((handle.center() - center).length() < 1.0);
        assert!(
            handle.left() < left || handle.right() > right,
            "{handle:?} reaches past the edge of the text shown, {left} to {right}"
        );
        assert!(
            clip.intersect(handle) == handle,
            "{handle:?} is cut off to {clip:?}"
        );
    }
}
