use super::*;
use crate::native::with_reactive_scope;
use crate::reactive::*;
use beui_core::display::{Flat, flatten_faded};
use beui_core::painter::Shape;
use std::time::Duration;

fn seen(items: Vec<Flat>, into: &mut Vec<Shape>) {
    for item in items {
        match item {
            Flat::Shape(shape, _) => into.push(shape),
            Flat::Group(opacity, _) if opacity < 0.01 => {}
            Flat::Group(_, inner) | Flat::Round(_, inner) => seen(inner, into),
        }
    }
}

/// The rows drawn in the view, each with where its top is, from the top on.
fn rows(output: &crate::native::FrameOutput, view: Rect) -> Vec<(usize, f32)> {
    let mut shapes = Vec::new();
    seen(flatten_faded(&output.main().layers), &mut shapes);
    let mut rows: Vec<(usize, f32)> = (shapes.into_iter())
        .filter_map(|shape| match shape {
            Shape::Text {
                origin,
                galley,
                clip,
                ..
            } => {
                let drawn = Rect::from_min_size(origin, galley.size()).intersect(clip);
                let row = galley.text().strip_prefix("Row ")?.parse().ok()?;
                (drawn.intersect(view).height() > 1.0).then_some((row, origin.y))
            }
            _ => None,
        })
        .collect();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));
    rows
}

#[test]
fn a_jump_during_a_jump_goes_on_from_the_last_place_whole() {
    let _root = RootScope::new();
    let api = ComponentRef::new();
    let mut harness = a_scroll_to_go_about_in(api);
    let view = harness.rect(harness.document().root().expect("a root"));
    let viewed = (view.height() / GLIDE_ROW) as usize;
    let mut at_rest = rows(&harness.frame(Vec::new()), view);
    assert!(at_rest.len() >= viewed);
    let step = viewed / 3;
    for to in [step, 2 * step, step, 3 * step, 150, 20, 20 + viewed, 0] {
        with_reactive_scope(harness.document_mut(), || {
            api.get().scroll_to(to as f32 * GLIDE_ROW)
        });
        let output = harness.frame(Vec::new());
        assert_eq!(pictures(&output), 1, "never one in another, to {to}");
        assert_eq!(
            rows(&output, view),
            at_rest,
            "it starts from what the last place shows, to {to}"
        );
        // What its place shows, which the next jump cuts short.
        let top = at_rest[0].1 - at_rest[0].0 as f32 * GLIDE_ROW;
        let inset = top.rem_euclid(GLIDE_ROW);
        let first = at_rest[0].0 as i64 - ((at_rest[0].1 - inset) / GLIDE_ROW).round() as i64;
        at_rest = (at_rest.iter())
            .map(|(row, y)| ((*row as i64 - first + to as i64) as usize, *y))
            .collect();
        for _ in 0..3 {
            harness.advance(Duration::from_millis(20));
            let output = harness.frame(Vec::new());
            assert_eq!(pictures(&output), 1);
            assert_eq!(harness.document().performance().latest().work.placed, 0);
            let shown = rows(&output, view);
            let tops = shown.iter().map(|(_, top)| *top);
            let edges = std::iter::once(view.top())
                .chain(tops)
                .chain([view.bottom()]);
            let edges: Vec<f32> = edges.collect();
            for pair in edges.windows(2) {
                assert!(
                    pair[1] - pair[0] <= GLIDE_ROW + 1.0,
                    "nothing of it is blank, to {to}: {shown:?}"
                );
            }
        }
    }
    harness.advance(Duration::from_millis(300));
    let output = harness.frame(Vec::new());
    assert_eq!(pictures(&output), 0);
    assert_eq!(rows(&output, view), at_rest);
}
