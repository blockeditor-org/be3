use super::*;

fn says(test: &DocumentTest, text: &str) -> bool {
    let document = test.document();
    let root = document.root().expect("the test built a root");
    find_text(document, root, text, Match::Exact).is_some()
}

/// The bar chart sample stacks each frame's phases in the chart colours, under a line at one
/// 60 Hz frame, and a click or the arrow keys pick a bar, which the legend then tells of.
#[test]
fn the_bar_chart_sample_stacks_each_frame_and_picks_one() {
    let mut test = alone(WIDE, Page::Tree);
    test.frame(Vec::new());
    reveal(&mut test, "demo.bar_chart");
    test.frame(Vec::new());
    assert!(says(&test, "1.8 ms"), "the newest frame is told of before any is picked");
    test.snapshot("the_bar_chart_stacks_each_frames_phases");

    let chart = test.rect_of("demo.bar_chart");
    // 60 places, 48 bars from the 13th: the bar keyed 16 (a spike) is in place 28.
    let place = chart.width() / 60.0;
    test.click(pos2(chart.left() + place * 28.5, chart.bottom() - 2.0));
    test.frame(Vec::new());
    assert!(says(&test, "17.2 ms"), "the picked frame's layout is told of");
    press_key(&mut test, beui::Key::ArrowRight);
    assert!(says(&test, "3.8 ms"), "the arrow keys pick the next frame");
    test.snapshot("a_bar_picked_in_the_bar_chart_is_tinted");
}
