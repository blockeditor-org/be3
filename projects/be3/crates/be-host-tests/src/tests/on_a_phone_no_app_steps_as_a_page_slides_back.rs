use super::*;

#[test]
fn on_a_phone_no_app_steps_as_a_page_slides_back() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "A line of the text."]);
    host.run(&["resize", "390x844"]);
    host.pause(600);

    host.run(&["step", "on"]);
    host.run(&["--no-settle", "back"]);
    // The page behind is asked for as the slide begins.
    for _ in 0..3 {
        host.run(&["--no-settle", "pause", "16"]);
    }
    host.run(&["frames"]);
    for _ in 0..4 {
        host.run(&["--no-settle", "pause", "16"]);
        let frames = host.run(&["frames"]);
        assert!(
            frames.contains("root passes") && !frames.contains("be3."),
            "only the root draws a frame of the slide: {frames}"
        );
    }
    host.run(&["step", "off"]);
    host.pause(600);
    host.wait("TreeItem \"A line of the text.\"");
    host.close();
}
