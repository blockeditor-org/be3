use super::*;

/// The frame the profiler tells of (`inspector.performance.frame`), by its number.
fn told(harness: &Harness) -> u64 {
    let inspector = harness.inspector();
    let document = &inspector.document;
    let node = find_text(
        document,
        inspector.find("inspector.performance.frame"),
        "Frame ",
        Match::Contains,
    )
    .expect("the profiler tells of a frame");
    let text = text_of(document, node);
    text["Frame ".len()..]
        .split(':')
        .next()
        .and_then(|number| number.parse().ok())
        .unwrap_or_else(|| panic!("{text:?} names a frame"))
}

/// Frames the document measures, as the pointer moves over it.
fn measured(harness: &mut Harness, frames: usize) {
    for step in 0..frames {
        harness.frame(vec![Input::PointerMoved(pos2(20.0 + step as f32, 20.0))]);
    }
}

/// A frame clicked in the profiler's chart stays told of while newer frames arrive, the arrow
/// keys step to the frames beside it, and Pause keeps the frames shown while the document goes
/// on measuring.
#[test]
fn a_frame_picked_in_the_profiler_stays_told_of_as_frames_arrive() {
    let _root = crate::reactive::RootScope::new();
    let HelloColumn { document, .. } = hello_column();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.toggle_inspector();
    harness.show_inspector_tab(crate::inspector::InspectorTab::Performance);
    measured(&mut harness, 4);

    let chart = {
        let inspector = harness.inspector();
        inspector
            .document
            .node_rect(inspector.find("inspector.performance.frames"))
            .expect("the chart is laid out")
    };
    // The newest frame stands at the right.
    harness.click(pos2(chart.right() - 1.0, chart.center().y));
    harness.frame(Vec::new());
    let picked = told(&harness);
    measured(&mut harness, 3);
    assert!(
        harness.document().performance().latest.number > picked,
        "newer frames arrived"
    );
    assert_eq!(told(&harness), picked, "the picked frame stays told of");
    harness.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(told(&harness), picked - 1, "Left steps to the frame before");

    harness.click(harness.inspector_center("inspector.performance.pause"));
    harness.frame(Vec::new());
    let paused_at = harness.document().performance().latest.number;
    measured(&mut harness, 3);
    harness.click(pos2(chart.right() - 1.0, chart.center().y));
    harness.frame(Vec::new());
    assert!(
        told(&harness) <= paused_at,
        "paused, the chart's newest frame is still one shown when it paused"
    );
}
