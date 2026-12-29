use super::*;

/// A finger comes down on the page a back gesture revealed, for another gesture as the last
/// returns: the system takes the finger back, and the text stays, whole. What shows once a gesture
/// is let go, called off with the app left or gone back, takes a tap at once.
#[test]
fn on_a_phone_a_second_back_gesture_begun_on_the_page_beneath_does_not_show_it() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.pause(600);
    let kind = kind_of_block(&mut host, "Text");
    host.run(&["tap", &kind]);
    host.pause(600);
    host.wait("Pane \"Text\"");

    host.run(&["back", "left"]);
    host.run(&["back", "1"]);
    host.pause(16);
    let text = host.place("Pane \"Text\"").0;
    assert!(text > 40.0, "the files show beside the text: {text}");
    host.run(&["touch", "down", "1=10,400"]);
    host.run(&["touch", "cancel", "1"]);
    host.run(&["back", "cancel"]);
    host.pause(1000);
    host.gone("#file-tree.filter");
    assert_eq!(host.place("Pane \"Text\"").0, 0.0, "the text is back whole");

    host.run(&["back", "left"]);
    host.run(&["back", "1"]);
    host.pause(16);
    host.run(&["background"]);
    host.run(&["foreground"]);
    host.run(&["tap", "#dock.back"]);
    let frames = frames_until_gone(&mut host);
    let row = file_row(&mut host, "Text");
    host.run(&["tap", &row]);
    host.pause(1000);
    assert_eq!(host.place("Pane \"Text\"").0, 0.0, "open after {frames}");

    host.run(&["back", "left"]);
    host.run(&["back", "1"]);
    host.pause(16);
    host.run(&["back", "commit"]);
    let frames = frames_until_gone(&mut host);
    let row = file_row(&mut host, "Text");
    host.run(&["tap", &row]);
    host.pause(1000);
    assert_eq!(host.place("Pane \"Text\"").0, 0.0, "open after {frames}");

    host.run(&["back", "left"]);
    host.run(&["back", "1"]);
    host.pause(16);
    host.run(&["back", "commit"]);
    host.pause(16);
    assert!(host.shown("Pane \"Text\""), "the text still slides away");
    let row = file_row(&mut host, "Text");
    let (x, y, ..) = host.place(&row);
    host.run(&["touch", "down", &format!("1={},{}", x + 80.0, y + 20.0)]);
    host.pause(80);
    host.run(&["touch", "up", "1"]);
    host.pause(1000);
    assert_eq!(host.place("Pane \"Text\"").0, 0.0, "open as it left");
    host.close();
}

/// The frames until the text's tab is gone, whose page back leads to then stands in its place.
fn frames_until_gone(host: &mut HostTest) -> u32 {
    let mut frames = 0;
    while host.shown("Button \"1 open tab\"") || host.shown("Pane \"Text\"") {
        host.pause(16);
        frames += 1;
        assert!(frames < 120, "the text never goes");
    }
    frames
}
