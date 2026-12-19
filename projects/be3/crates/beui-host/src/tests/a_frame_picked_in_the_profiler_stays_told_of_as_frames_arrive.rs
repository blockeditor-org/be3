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

/// Before any pick the profiler tells of the newest frame, so what it tells of rises as frames
/// arrive. A frame clicked in its chart stays told of while newer frames arrive, the arrow keys
/// step to the frames beside it, and Escape lets it go. Pause keeps the frames shown, and so the
/// frame told of, while the document goes on measuring.
#[test]
fn a_frame_picked_in_the_profiler_stays_told_of_as_frames_arrive() {
    let _root = crate::reactive::RootScope::new();
    let HelloColumn { document, .. } = hello_column();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.toggle_inspector();
    harness.show_inspector_tab(crate::inspector::InspectorTab::Performance);
    measured(&mut harness, 4);
    let newest = told(&harness);
    measured(&mut harness, 3);
    assert!(
        told(&harness) > newest,
        "with none picked, the newest frame is told of as frames arrive"
    );

    let chart = {
        let inspector = harness.inspector();
        inspector
            .document
            .node_rect(inspector.find("inspector.performance.frames"))
            .expect("the chart is laid out")
    };
    // The newest frame stands at the right. Once the pointer leaves the chart, the frame told of
    // is the one picked rather than the one under the pointer.
    harness.click(pos2(chart.right() - 1.0, chart.center().y));
    measured(&mut harness, 1);
    let picked = told(&harness);
    measured(&mut harness, 3);
    assert!(
        harness.document().performance().latest().number > picked,
        "newer frames arrived"
    );
    assert_eq!(told(&harness), picked, "the picked frame stays told of");
    harness.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(told(&harness), picked - 1, "Left steps to the frame before");
    harness.key(Key::Escape, Modifiers::NONE);
    measured(&mut harness, 2);
    assert!(
        told(&harness) > picked,
        "once Escape lets the pick go, the newest frame is told of again"
    );

    harness.click(harness.inspector_center("inspector.performance.pause"));
    harness.frame(Vec::new());
    let paused = told(&harness);
    measured(&mut harness, 3);
    assert!(
        harness.document().performance().latest().number > paused,
        "the document goes on measuring"
    );
    assert_eq!(
        told(&harness),
        paused,
        "paused, the frame told of stays the newest shown when it paused"
    );
    harness.click(pos2(chart.right() - 1.0, chart.center().y));
    harness.frame(Vec::new());
    assert!(
        told(&harness) <= paused,
        "paused, the chart's newest frame is still one shown when it paused"
    );
}
