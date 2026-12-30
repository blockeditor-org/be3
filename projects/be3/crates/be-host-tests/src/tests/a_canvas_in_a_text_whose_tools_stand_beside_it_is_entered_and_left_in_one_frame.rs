use super::*;

/// The tool bar of a canvas in a text, docked beside the page, and the text's own bar beneath it
/// each take room from the page. As the canvas is entered and left again, one goes, the other
/// comes and the page lies between them in one frame, where each app draws in time.
#[test]
fn a_canvas_in_a_text_whose_tools_stand_beside_it_is_entered_and_left_in_one_frame() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    let inside = add_a_canvas_to_a_text(&mut host);
    let (x, y, width, height) = host.place("Pane \"Canvas\"");
    let beneath = format!("{:.0},{:.0}", x + width / 2.0, y + height + 200.0);
    dock_its_tools(&mut host, &inside, "beside.left");
    let page = host.place("Pane \"Text\"");
    let page = (page.0, page.1, page.2, 720.0 - page.1);
    let drawn = |shot: &Shot| shot.within(page).collect::<Vec<_>>();
    for at in [&inside, &beneath] {
        let before = drawn(&Shot::of(&mut host, 1100.0));
        host.run(&["step", "on"]);
        host.run(&["--no-settle", "click", at]);
        let frames: Vec<_> = (0..6)
            .map(|_| drawn(&Shot::of(&mut host, 1100.0)))
            .collect();
        host.run(&["step", "off"]);
        host.run(&["settle"]);
        let after = drawn(&Shot::of(&mut host, 1100.0));
        assert!(before != after, "the page changes hands");
        let kinds: Vec<_> = (frames.iter())
            .map(|frame| (*frame == before, *frame == after))
            .collect();
        let changes = kinds.iter().skip_while(|(was, _)| *was);
        assert!(changes.clone().count() > 0, "{kinds:?}");
        assert!(changes.clone().all(|(_, now)| *now), "{kinds:?}");
    }
    host.close();
}
