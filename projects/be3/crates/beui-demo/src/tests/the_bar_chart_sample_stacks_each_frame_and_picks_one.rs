use super::*;

fn says(test: &DocumentTest, text: &str) -> bool {
    let document = test.document();
    let root = document.root().expect("the test built a root");
    find_text(document, root, text, Match::Exact).is_some()
}

/// The bar chart sample stacks each frame's phases in the chart colours, under a line at one
/// 60 Hz frame. The legend tells of the bar pointed at, else the one picked (by a click or the
/// keys), else the newest; Escape lets the pick go, and Home and End pick the ends. The bar
/// pointed at and the one picked are banded apart in every theme.
#[test]
fn the_bar_chart_sample_stacks_each_frame_and_picks_one() {
    let mut test = alone(WIDE, Page::Tree);
    test.frame(Vec::new());
    reveal(&mut test, "demo.bar_chart");
    test.frame(Vec::new());
    assert!(
        says(&test, "1.8 ms"),
        "the newest frame is told of before any is picked"
    );
    test.snapshot("the_bar_chart_stacks_each_frames_phases");

    let chart = test.rect_of("demo.bar_chart");
    // 60 places, 48 bars from the 13th: the bar keyed `key` stands in place 12 + key.
    let place = chart.width() / 60.0;
    let bar = |key: f32| pos2(chart.left() + place * (12.5 + key), chart.bottom() - 2.0);
    let away = pos2(chart.center().x, chart.top() - 40.0);
    // The bar keyed 16 is a spike.
    test.click(bar(16.0));
    test.frame(vec![Input::PointerMoved(away)]);
    assert!(
        says(&test, "17.2 ms"),
        "the picked frame's layout is told of"
    );
    press_key(&mut test, beui::Key::ArrowRight);
    assert!(says(&test, "3.8 ms"), "the arrow keys pick the next frame");
    test.snapshot("a_bar_picked_in_the_bar_chart_is_tinted");

    // The bar keyed 27, another spike, pointed at while 17 stays picked.
    test.frame(vec![Input::PointerMoved(bar(27.0))]);
    assert!(
        says(&test, "19.6 ms"),
        "the bar pointed at is told of over the one picked"
    );
    for (theme, name) in [
        (
            beui::ThemeKind::Dark,
            "a_bar_pointed_at_is_banded_apart_from_the_one_picked_dark",
        ),
        (
            beui::ThemeKind::Light,
            "a_bar_pointed_at_is_banded_apart_from_the_one_picked_light",
        ),
        (
            beui::ThemeKind::EPaper,
            "a_bar_pointed_at_is_banded_apart_from_the_one_picked_epaper",
        ),
    ] {
        test.context().preferences().set_layer(
            beui::PreferenceSource::Program,
            beui::PreferenceLayer {
                theme: Some(theme),
                ..beui::PreferenceLayer::EMPTY
            },
        );
        test.frame(Vec::new());
        test.snapshot(name);
    }
    test.frame(vec![Input::PointerMoved(away)]);
    assert!(
        says(&test, "3.8 ms"),
        "the pointer gone, the picked frame is told of again"
    );

    press_key(&mut test, beui::Key::Home);
    // The oldest, keyed 0: 2.0 + 0 + 0.
    assert!(says(&test, "2.0 ms"), "Home picks the oldest frame");
    press_key(&mut test, beui::Key::Escape);
    assert!(
        says(&test, "1.8 ms"),
        "Escape lets the pick go, and the newest is told of"
    );
    press_key(&mut test, beui::Key::Home);
    press_key(&mut test, beui::Key::End);
    assert!(says(&test, "1.8 ms"), "End picks the newest frame");
    press_key(&mut test, beui::Key::ArrowLeft);
    assert!(!says(&test, "1.8 ms"), "Left steps back from the newest");
    press_key(&mut test, beui::Key::ArrowRight);
    press_key(&mut test, beui::Key::ArrowRight);
    assert!(
        says(&test, "1.8 ms"),
        "Right past the newest lets the pick go"
    );
}
