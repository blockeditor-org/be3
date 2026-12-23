use be_lib_window_system::app::SafeArea;

use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::{Dialog, List, ListItem, Scroll, Space};

const TOP: f32 = 24.0;
const BOTTOM: f32 = 48.0;

/// A page is laid out clear of the system's bars and the keyboard. Its scroll alone reaches
/// under them, with what it scrolls clear of them at rest, and a dialog dims all of the window.
#[test]
fn a_page_scrolls_under_what_covers_its_windows_edges() {
    let _root = RootScope::new();
    let [bar, scroll, first, last] = std::array::from_fn(|_| NodeRef::new());
    let asking = create_signal(false);
    let document = build_node(move || {
        view! {
            <List spacing=Space::None>
                <Frame @node_ref=&bar height=40.0 />
                <ListItem grow=1.0>
                    <Scroll @node_ref=&scroll>
                        <Frame @node_ref=&first height=400.0 />
                        <Frame @node_ref=&last height=400.0 />
                    </Scroll>
                </ListItem>
                <Dialog open={asking} title="Leave" on_dismiss={|| {}}>
                    <Frame height=40.0 />
                </Dialog>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    assert_eq!(harness.rect(bar.get()).top(), 0.0);
    assert_eq!(harness.rect(scroll.get()).bottom(), VIEWPORT.y);

    harness.safe_area = SafeArea {
        top: TOP,
        bottom: BOTTOM,
        ..SafeArea::default()
    };
    harness.settle();
    let shown = harness.rect(scroll.get());
    assert_eq!(harness.rect(bar.get()).top(), TOP, "a bar takes no insets");
    assert_eq!(shown.top(), TOP + 40.0);
    assert_eq!(shown.bottom(), VIEWPORT.y, "the scroll takes the last one");
    assert_eq!(harness.rect(first.get()).top(), shown.top());

    harness.frame(vec![
        Input::PointerMoved(shown.center()),
        Input::Scroll(ScrollDelta::Pixels(Vec2::new(0.0, -5000.0))),
    ]);
    harness.settle();
    assert_eq!(
        harness.rect(last.get()).bottom(),
        VIEWPORT.y - BOTTOM,
        "its end stops clear of what covers it"
    );

    asking.set(true);
    harness.settle();
    let output = harness.frame(Vec::new());
    let window = Rect::from_min_size(Pos2::ZERO, VIEWPORT);
    let shapes = output.main().shapes();
    let covered = shapes.iter().any(|shape| match shape {
        Shape::Rect { rect, .. } => *rect == window,
        _ => false,
    });
    assert!(covered, "the scrim covers the window");
}
