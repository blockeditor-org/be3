use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;

/// What it scrolls, and the surface and its line, which follow it: its scrim's strength follows it too,
/// which only paints. Here it comes from below its lowest stop, so the cut of what it holds, and that
/// back in its place, move too.
#[test]
fn a_moving_sheet_places_only_what_moved() {
    let _root = RootScope::new();
    let open = create_signal(false);
    let document = build_node(move || {
        view! {
            <ModalSheet open={open} detent=Detent::Fit on_dismiss={move || open.set(false)}>
                <Frame height=120.0 />
            </ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.frame(Vec::new());
    open.set(true);
    for _ in 0..4 {
        harness.frame(Vec::new());
    }
    for frame in 0..4 {
        harness.frame(Vec::new());
        let work = harness.document().performance().latest().work;
        assert_eq!(work.placed, 5, "frame {frame}: {work:?}");
    }
}
