use super::*;

#[test]
fn a_tab_dropped_at_an_edge_of_a_page_over_another_lands_beside_its_whole_tab() {
    for side in [
        vec2(-1.0, 0.0),
        vec2(1.0, 0.0),
        vec2(0.0, -1.0),
        vec2(0.0, 1.0),
    ] {
        let mut stack = pages(Vec2::new(1000.0, 700.0));
        stack.over_the_files();
        stack.open(13, true);
        stack.harness.settle();
        stack.change(|stack| stack.layout.show(&12));
        stack.harness.settle();
        let page = stack.harness.document();
        let rect = page
            .node_rect(stack.harness.find("content.12"))
            .expect("the page shows");
        let edge = rect.center() + side * (rect.size() / 2.0 - Vec2::splat(12.0));
        let from = stack.harness.center(stack.harness.find("dock.tab.13"));
        stack.harness.frame(vec![Input::PointerMoved(from)]);
        for pressed in [true, false] {
            stack.harness.frame(vec![Input::PointerButton {
                pos: if pressed { from } else { edge },
                button: PointerButton::Primary,
                pressed,
            }]);
            if pressed {
                for step in 1..=8 {
                    let at = from + (edge - from) * (step as f32 / 8.0);
                    stack.harness.frame(vec![Input::PointerMoved(at)]);
                }
                stack.harness.settle();
            }
        }
        stack.harness.settle();
        let shows = |stack: &Stack, page: u64| stack.left(page).is_some();
        assert!(
            shows(&stack, 12) && shows(&stack, 13),
            "side by side: {side:?}"
        );
        assert!(!shows(&stack, 11), "{side:?}");
        stack.presses("dock.tabs.back");
        assert!(shows(&stack, 11) && shows(&stack, 13), "{side:?}");
    }
}
