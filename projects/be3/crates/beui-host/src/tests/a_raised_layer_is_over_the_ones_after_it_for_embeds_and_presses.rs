use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// What comes first in `Layers` and is raised lies over the embed after it, for drawing and for
/// the pointer, and takes no press while it is inert, nor counts as taking one.
#[test]
fn a_raised_layer_is_over_the_ones_after_it_for_embeds_and_presses() {
    let _root = RootScope::new();
    let inert = create_signal(false);
    let (bar, page) = (create_signal(false), create_signal(false));
    let document = build_node(move || {
        view! {
            <Frame height=100.0>
                <Layers>
                    <Frame raised=true inert={inert} @test_id="bar">
                        <Interactive on_hover_change={move |over: bool| bar.set(over)}>
                            <Frame />
                        </Interactive>
                    </Frame>
                    <Interactive on_hover_change={move |over: bool| page.set(over)}>
                        <Embed slot={EmbedSlot::new()} @test_id="page" />
                    </Interactive>
                </Layers>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let mark = harness.find("bar");
    harness
        .document_mut()
        .set_above_embeds(mark, Some(AboveEmbeds::Paints));
    for (still, over) in [(false, (true, false)), (true, (false, true))] {
        inert.set(still);
        harness.settle();
        harness.hover(pos2(10.0 + f32::from(u8::from(still)), 10.0));
        let document = harness.document();
        assert!(document.paint_order(mark) > document.paint_order(harness.find("page")));
        assert_eq!((bar.get_untracked(), page.get_untracked()), over);
        assert_eq!(document.overlay_painted_rects(WindowId::MAIN).len(), 1);
        assert_eq!(document.overlay_rects(WindowId::MAIN).is_empty(), still);
    }
}
