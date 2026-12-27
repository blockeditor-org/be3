use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

#[test]
fn a_caret_handle_is_not_drawn_once_its_line_has_scrolled_out() {
    let _root = crate::reactive::RootScope::new();
    let area = NodeRef::new();
    let document = build_node(move || {
        let lines = "a line\n".repeat(40);
        let document =
            Arc::new(TextBuffer::new(lines.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        view! {
            <Frame height=120.0>
                <TextArea @node_ref=&area state={state} />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let surface = harness
        .document()
        .api::<TextAreaSurfaceApi>(area.get())
        .surface();
    let visible = harness.rect(surface);
    let first_line = pos2(visible.center().x, visible.top() + 16.0);
    harness.touch(TouchPhase::Start, first_line);
    harness.touch(TouchPhase::End, first_line);
    harness.advance(Duration::from_secs(1));
    assert_eq!(drawn_handles(&mut harness), 1);

    harness.scroll_at(visible.center(), vec2(0.0, -200.0), Modifiers::NONE);
    harness.advance(Duration::from_secs(1));
    assert_eq!(drawn_handles(&mut harness), 0, "its line is out of sight");

    harness.scroll_at(visible.center(), vec2(0.0, 200.0), Modifiers::NONE);
    harness.advance(Duration::from_secs(1));
    assert_eq!(drawn_handles(&mut harness), 1, "its line is back");
}

fn drawn_handles(harness: &mut Harness) -> usize {
    let output = harness.frame(Vec::new());
    output
        .main()
        .shapes()
        .iter()
        .filter(|shape| {
            matches!(shape, crate::native::Shape::Rect { rect, clip, .. }
                if rect.size() == Vec2::splat(beui::HANDLE_RADIUS * 2.0)
                    && clip.intersects(*rect))
        })
        .count()
}
