use super::a_text_scrolled_just_before_the_window_closes_reopens_where_it_was::top_line;
use super::*;

/// The swipe begins under the tool bar, on the text, and goes over the bar, a view of its own whose
/// points are not the text's, before the system takes the finger. The text goes as far as the
/// finger did and stays there.
#[test]
fn on_a_phone_a_swipe_home_over_a_texts_tool_bar_leaves_the_text_where_it_was() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.pause(600);
    let kind = kind_of_block(&mut host, "Text");
    host.run(&["tap", &kind]);
    host.pause(600);
    host.wait("MultilineTextInput focused");
    let text = (1..=200).map(|line| format!("Line {line}\n"));
    host.run(&["clipboard", &text.collect::<String>()]);
    host.key("ctrl+v");
    host.pause(1000);
    host.run(&["scroll", "#text.surface", "-1500"]);
    let before = top_line(&mut host);
    assert!(before < 180, "well short of the end: {before}");

    let (x, y, width, height) = host.place("#text.format");
    let x = x + width / 2.0;
    let under = y + height + 6.0;
    let at = |y: f32| format!("1={x},{y}");
    host.run(&["touch", "down", &at(under)]);
    for up in [0.0, 14.0, 16.0, 18.0] {
        host.run(&["touch", "move", &at(under - up)]);
    }
    host.run(&["touch", "cancel", "1"]);
    host.pause(1000);
    let after = top_line(&mut host);
    assert!(
        after.abs_diff(before) <= 1,
        "the text stays by the finger: line {before}, then {after}"
    );
    host.close();
}
