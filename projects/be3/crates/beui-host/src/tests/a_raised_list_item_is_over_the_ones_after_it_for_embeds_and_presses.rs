use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// A list draws a raised item over the ones after it (one carried in a `Reorder`), so the embed
/// in it is over theirs, and the pointer is on it where they overlap.
#[test]
fn a_raised_list_item_is_over_the_ones_after_it_for_embeds_and_presses() {
    let _root = RootScope::new();
    let raised = create_signal(true);
    let (first, second) = (create_signal(false), create_signal(false));
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame raised={raised} translate={vec2(0.0, 20.0)}>
                    <Interactive on_hover_change={move |over: bool| first.set(over)}>
                        <Frame height=40.0>
                            <Embed slot={EmbedSlot::new()} @test_id="first" />
                        </Frame>
                    </Interactive>
                </Frame>
                <Interactive on_hover_change={move |over: bool| second.set(over)}>
                    <Frame height=40.0 @test_id="under">
                        <Embed slot={EmbedSlot::new()} @test_id="second" />
                    </Frame>
                </Interactive>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let first_over = |harness: &Harness| {
        let order = |id: &str| harness.document().paint_order(harness.find(id));
        order("first") > order("second")
    };
    let hovered = || (first.get_untracked(), second.get_untracked());
    let overlap = harness.rect(harness.find("under")).min + vec2(10.0, 10.0);
    harness.hover(overlap);
    assert!(first_over(&harness));
    assert_eq!(hovered(), (true, false));

    raised.set(false);
    harness.settle();
    harness.hover(overlap + vec2(1.0, 0.0));
    assert!(!first_over(&harness));
    assert_eq!(hovered(), (false, true));
}
