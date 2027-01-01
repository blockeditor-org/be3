use be_lib_window_system::app::SafeArea;

use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::{List, ListItem, Scroll, Space};

const TOP: f32 = 24.0;
const BOTTOM: f32 = 76.0;
const CLEAR: f32 = VIEWPORT.y - TOP - BOTTOM;
const ROW: f32 = 20.0;

/// A page's scroll reaches under the window's bars, but a page of it, its sticky child and its
/// scrollbar are what is clear of them.
#[test]
fn a_scroll_under_the_bars_pages_sticks_and_shows_its_bar_clear_of_them() {
    let _root = RootScope::new();
    let [scroll, header, first] = std::array::from_fn(|_| NodeRef::new());
    let document = build_node(move || {
        view! {
            <Scroll @node_ref=&scroll>
                <List spacing=Space::None>
                    <ListItem sticky=Sticky::Start>
                        <Frame @node_ref=&header height={ROW} />
                    </ListItem>
                    <Frame @node_ref=&first height=2000.0 />
                </List>
            </Scroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.safe_area = SafeArea {
        top: TOP,
        bottom: BOTTOM,
        ..SafeArea::default()
    };
    harness.settle();
    let top = |harness: &Harness, node: NodeRef| harness.rect(node.get()).top();
    assert_eq!(harness.rect(scroll.get()).height(), VIEWPORT.y);
    assert_eq!(top(&harness, header), TOP);

    let bar = scrollbar_of(&harness, scroll.get());
    let track = track_within(&harness, bar);
    assert!(track.top() >= TOP && track.bottom() <= VIEWPORT.y - BOTTOM);
    assert!(track.height() > CLEAR - 10.0);

    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::PageDown, Modifiers::NONE);
    harness.settle();
    assert_eq!(
        top(&harness, first),
        TOP + ROW - CLEAR,
        "a page is what shows"
    );
    assert_eq!(top(&harness, header), TOP, "it sticks clear of the bar");

    let below = pos2(track.center().x, track.bottom() - 2.0);
    harness.frame(vec![Input::PointerMoved(below)]);
    harness.click(below);
    harness.settle();
    assert_eq!(top(&harness, first), TOP + ROW - CLEAR * 2.0);
}
