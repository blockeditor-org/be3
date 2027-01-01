use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::{HostPlacement, WindowId, WindowPlacement, WindowReport};

/// A bar in a window of its own over a page's: a finger that begins in the page is told of in the
/// bar's points while it is over the bar.
#[test]
fn a_finger_dragging_a_scroll_moves_it_no_further_than_itself_over_another_window() {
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
                    size={vec2(180.0, 40.0)}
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
    for (window, origin) in [(page, pos2(100.0, 50.0)), (bar, pos2(110.0, 390.0))] {
        harness.report_window(WindowReport::Moved { window, origin });
    }
    harness.frame(Vec::new());
    let offset = |harness: &Harness| {
        let document = harness.document();
        let offset = document.first_offset_within(scroll);
        document.offset_value(offset.expect("a scroll lays its content out in an offset"))
    };

    // Under the bar, 390 down the page; the bar covers 340 to 380 of it.
    let touch = |harness: &mut Harness, window, phase, pos| {
        harness.frame_in(window, vec![touch_event(1, phase, pos)]);
    };
    touch(&mut harness, page, TouchPhase::Start, pos2(100.0, 390.0));
    for y in [36.0, 26.0, 16.0] {
        touch(&mut harness, bar, TouchPhase::Move, pos2(90.0, y));
    }
    let dragged = offset(&harness);
    assert!(
        (0.0..=34.0).contains(&dragged) && dragged >= 20.0,
        "the finger went 34 points: {dragged}"
    );
    touch(&mut harness, bar, TouchPhase::Cancel, pos2(90.0, 16.0));
    harness.settle();
    assert_eq!(
        offset(&harness),
        dragged,
        "a finger taken away flings nothing"
    );

    touch(&mut harness, page, TouchPhase::Start, pos2(100.0, 390.0));
    for y in [36.0, 26.0, 16.0] {
        touch(&mut harness, bar, TouchPhase::Move, pos2(90.0, y));
    }
    for y in [320.0, 340.0, 360.0, 382.0] {
        touch(&mut harness, page, TouchPhase::Move, pos2(100.0, y));
    }
    assert_eq!(
        offset(&harness),
        dragged,
        "back where it took hold of the page, the finger brought it back"
    );
}
