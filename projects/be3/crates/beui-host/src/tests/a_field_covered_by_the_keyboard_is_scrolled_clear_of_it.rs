use be_lib_window_system::app::SafeArea;

use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::{List, Scroll, Space, TextInput};

const KEYBOARD: f32 = 120.0;

/// The page's scroll goes on under the keyboard, but the field being typed in does not.
#[test]
fn a_field_covered_by_the_keyboard_is_scrolled_clear_of_it() {
    let _root = RootScope::new();
    let [scroll, field] = std::array::from_fn(|_| NodeRef::new());
    let document = build_node(move || {
        view! {
            <List spacing=Space::None>
                <ListItem grow=1.0>
                    <Scroll @node_ref=&scroll>
                        <Frame height=240.0 />
                        <TextInput @node_ref=&field value="" />
                        <Frame height=400.0 />
                    </Scroll>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let at = harness.rect(field.get());
    assert!(at.bottom() <= VIEWPORT.y && at.top() > VIEWPORT.y - KEYBOARD);
    harness.click(at.center());
    harness.settle();
    assert_eq!(harness.rect(field.get()), at);

    harness.safe_area = SafeArea {
        bottom: KEYBOARD,
        ..SafeArea::default()
    };
    harness.settle();
    assert_eq!(harness.rect(scroll.get()).bottom(), VIEWPORT.y);
    let clear = VIEWPORT.y - KEYBOARD - harness.rect(field.get()).bottom();
    assert!(
        (0.0..4.0).contains(&clear),
        "it rests on the keyboard, its focus ring clear of it, {clear}"
    );
}
