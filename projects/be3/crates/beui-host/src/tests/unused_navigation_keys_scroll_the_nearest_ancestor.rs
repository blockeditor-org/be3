use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn unused_navigation_keys_scroll_the_nearest_ancestor() {
    let _root = crate::reactive::RootScope::new();
    let (scroll, slider) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <PlainScroll @node_ref=&scroll>
                <Button label="Press" />
                <Slider @node_ref=&slider value=0.5 />
                <ForEach value={indices(20)}>|_: usize|
                    <Text color=Color32::WHITE>"Content"</Text>
                </ForEach>
            </PlainScroll>
        }
    });
    let (scroll, slider) = (scroll.get(), slider.get());
    let mut harness = Harness::sized(document, Vec2::new(300.0, 100.0));
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(harness.document().scroll_offset(scroll), 40.0);
    harness.key(Key::PageUp, Modifiers::NONE);
    assert_eq!(harness.document().scroll_offset(scroll), 0.0);
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    assert!(
        harness
            .document()
            .api::<styled::SliderApi>(slider)
            .value()
            .get()
            < 0.5
    );
    assert_eq!(harness.document().scroll_offset(scroll), 0.0);
}
