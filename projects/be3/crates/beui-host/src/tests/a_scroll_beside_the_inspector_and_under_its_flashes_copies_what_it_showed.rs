use super::*;
use crate::geometry::vec2;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Scroll;

#[component]
fn ShadedBands(count: usize) -> DynamicSegment<ListItem> {
    view! {
        <ForEach value={indices(count)}>|index: usize|
            <Frame height=40.0 fill={Color32::from_gray((index * 6) as u8)} radius=0.0 />
        </ForEach>
    }
}

/// The window's other documents and the shapes drawn over a scroll take its copy away only
/// where they paint, not wherever their bounds reach: with the inspector open beside the page
/// (its document spans the window) and its repaint flashes drawn over the scroll, every wheel
/// step is still copied, and what the flashes paint over it is painted again where it is and
/// where the copy carried it.
#[test]
fn a_scroll_beside_the_inspector_and_under_its_flashes_copies_what_it_showed() {
    for flashing in [false, true] {
        let _root = crate::reactive::RootScope::new();
        let document = build_node(move || {
            view! {
                <Frame height=400.0>
                    <Scroll @test_id="scroll" style={plain_scroll()}>
                        <ShadedBands count=40 />
                    </Scroll>
                </Frame>
            }
        });
        let mut harness = Harness::sized(document, WIDE_VIEWPORT);
        harness.toggle_inspector();
        harness.show_inspector_tab(crate::inspector::InspectorTab::Performance);
        harness.frame(Vec::new());
        if flashing {
            harness.click(harness.damage_flash_toggle_center());
            harness.frame(Vec::new());
        }
        let scroll = harness.rect(harness.find("scroll"));
        harness.frame(vec![Input::PointerMoved(scroll.center())]);
        harness.frame(Vec::new());
        for step in 0..4 {
            let output = harness.frame(vec![Input::Scroll(ScrollDelta::Pixels(vec2(0.0, -25.0)))]);
            let main = output.main();
            let moved = main
                .moved
                .unwrap_or_else(|| panic!("step {step} (flashing {flashing}) is copied"));
            assert_eq!(moved.by, vec2(0.0, -25.0));
            // Each flash drawn over the moved rows is painted again where it is and where the
            // copy carried what it drew there.
            let (from, to) = (moved.from, moved.to());
            let flashes: Vec<Rect> = main
                .shapes()
                .iter()
                .filter_map(|shape| match shape {
                    crate::painter::Shape::Rect {
                        rect,
                        stroke_width,
                        color,
                        clip,
                        ..
                    } if *stroke_width > 0.0
                        && color.to_array()[..3] == crate::flash::REPAINT.to_array()[..3] =>
                    {
                        Some(rect.expand(*stroke_width).intersect(*clip))
                    }
                    _ => None,
                })
                .collect();
            assert!(
                flashes.is_empty() != (flashing && step > 0) || (flashing && step == 0),
                "step {step} (flashing {flashing}) draws its flashes: {flashes:?}"
            );
            for flash in flashes {
                for needed in [
                    flash.intersect(to),
                    flash.intersect(from).translate(moved.by),
                ] {
                    let missed: Vec<Rect> = needed
                        .subtract(main.damage.rects())
                        .into_iter()
                        .filter(Rect::is_positive)
                        .collect();
                    assert!(
                        !needed.is_positive() || missed.is_empty(),
                        "step {step}: the flash {flash:?} leaves {missed:?} of {needed:?} \
                         unpainted in {:?}",
                        main.damage.rects()
                    );
                }
            }
            // The rows the copy exposed, and the outline a flash draws over them where it is and
            // where the copy carried it: nothing near the whole scroll.
            for rect in main.damage.rects() {
                let within = rect.intersect(scroll);
                assert!(
                    !within.is_positive() || within.height() <= 2.0 * 25.0 + 4.0,
                    "step {step} (flashing {flashing}) repaints {rect:?} of the scroll {scroll:?}"
                );
            }
        }
    }
}
