use super::*;

/// A deck keeps how each of its slides shows, by the slide, as the slide's editor is made anew.
#[test]
fn a_slide_is_where_it_was_panned_to_once_a_presentation_stops() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Presentation");
    for (page, shown) in [
        ("Title page", "Slide 1 of 1"),
        ("Regular page", "Slide 2 of 2"),
    ] {
        host.click("#presentation.add");
        choose_type(&mut host, page);
        host.wait(shown);
    }
    let present = |host: &mut HostTest, key: Option<&str>, zoom: &str| {
        host.click("#presentation.present");
        host.wait("#presentation.playback");
        for key in key.into_iter().chain(["Escape"]) {
            host.key(key);
        }
        host.gone("#presentation.playback");
        host.wait(&format!("Button \"{zoom}\" #editor.zoom"));
    };
    present(&mut host, None, "100%");
    host.wait("Label value=\"Header\"");
    host.click("#editor.zoom_in");
    host.pause(600);
    host.wait("Button \"125%\" #editor.zoom");
    let header = host.place("Label value=\"Header\"");

    present(&mut host, Some("ArrowLeft"), "100%");
    present(&mut host, Some("ArrowRight"), "125%");
    host.run(&["settle"]);
    assert_eq!(host.place("Label value=\"Header\""), header);
    host.close();
}
