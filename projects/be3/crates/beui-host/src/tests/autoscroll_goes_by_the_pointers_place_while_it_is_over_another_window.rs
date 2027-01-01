use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::{HostPlacement, WindowId, WindowPlacement, WindowReport};

/// A bar in a window of its own over a page that a middle click scrolls: the pointer goes onto it
/// just above where it started, though far below that in the bar's own points.
#[test]
fn autoscroll_goes_by_the_pointers_place_while_it_is_over_another_window() {
    let _root = RootScope::new();
    let (page, bar) = (WindowId::next(), WindowId::next());
    let scroll = NodeRef::new();
    let document = build_node(move || {
        let placed = |name: &str| WindowPlacement::Host(HostPlacement(name.to_owned()));
        view! {
            <Layers>
                <Window
                    id={Some(page)}
                    size={vec2(200.0, 400.0)}
                    placement={placed("page")}
                >|_handle: WindowHandle|
                    <PlainScroll @node_ref=&scroll>
                        <Frame height=4000.0 />
                    </PlainScroll>
                </Window>
                <Window
                    id={Some(bar)}
                    size={vec2(180.0, 300.0)}
                    placement={placed("bar")}
                >|_handle: WindowHandle|
                    <Frame />
                </Window>
            </Layers>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    for (window, origin) in [(page, pos2(100.0, 250.0)), (bar, pos2(110.0, 50.0))] {
        harness.report_window(WindowReport::Moved { window, origin });
    }
    harness.frame(Vec::new());
    let offset = |harness: &Harness| {
        let document = harness.document();
        let offset = document.first_offset_within(scroll);
        document.offset_value(offset.expect("a scroll lays its content out in an offset"))
    };
    let at = pos2(100.0, 101.0);
    let middle = |pressed| Input::PointerButton {
        pos: at,
        button: PointerButton::Middle,
        pressed,
    };
    harness.frame_in(page, vec![Input::PointerMoved(at)]);
    harness.frame_in(page, vec![middle(true)]);
    harness.frame_in(page, vec![middle(false)]);
    harness.frame(Vec::new());

    // The bar's 298 is the page's 98.
    for x in [90.0, 91.0, 92.0] {
        harness.frame_in(bar, vec![Input::PointerMoved(pos2(x, 298.0))]);
        harness.frame(Vec::new());
    }
    assert_eq!(
        offset(&harness),
        0.0,
        "it hardly moved from where it started"
    );
    harness.frame_in(page, vec![Input::PointerMoved(pos2(100.0, 201.0))]);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(offset(&harness) > 0.0, "it does scroll");
}
