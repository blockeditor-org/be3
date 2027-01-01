use super::*;
use crate::reactive::*;

const STEP: f32 = 10.0;

/// In its window, and as a layer its host shows larger, smaller or as it is, as an app's sheet is,
/// solid and on glass.
#[test]
fn a_list_scrolled_in_a_sheet_repaints_only_what_it_uncovers() {
    let shown = [None, Some(0.5), Some(1.0), Some(2.0)];
    let shown = shown
        .into_iter()
        .flat_map(|scale| [(scale, None), (scale, Some("glass"))]);
    for (escapes, effect) in shown {
        let _root = crate::reactive::RootScope::new();
        let sheet = NodeRef::new();
        let closed = create_signal(0);
        let rows = create_signal(SHEET_ROWS);
        let document = sheet_around_a_list(styled::Detent::Middle, sheet, closed, rows);
        let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
        if let Some(scale) = escapes {
            let context = harness.context();
            context.windows().set_layer_space(
                WindowId::MAIN,
                Some(crate::LayerSpace {
                    to_host: crate::HostTransform {
                        scale: Vec2::splat(scale),
                        ..LAYER_SPACE.to_host
                    },
                    effect,
                    ..LAYER_SPACE
                }),
            );
            harness.frame(Vec::new());
        }
        harness.settle();
        let list = harness.find("list");
        let at = harness.center(list);
        let scroll = vec![Input::Scroll(ScrollDelta::Pixels(vec2(0.0, -STEP)))];
        harness.frame(vec![Input::PointerMoved(at)]);
        // Until its scrollbar shows.
        for _ in 0..20 {
            harness.frame(scroll.clone());
        }
        assert!(harness.document().scroll_offset(list) > 100.0);

        let frame = harness.frame(scroll);
        let output = match escapes {
            Some(_) => &frame.escaped[0].output,
            None => frame.main(),
        };
        let moved = output.moved().expect("what the list showed is copied");
        // A sheet is as large whatever scale its app is shown at.
        assert_eq!(moved.by, vec2(0.0, -STEP));
        let area = |rect: &Rect| rect.width() * rect.height();
        let painted: f32 = output.damage.rects().iter().map(area).sum();
        assert!(
            painted < area(&moved.to()) / 4.0,
            "escaped {escapes:?}, {effect:?}: {painted} of {} are painted: {:?}",
            area(&moved.to()),
            output.damage.rects()
        );
    }
}
