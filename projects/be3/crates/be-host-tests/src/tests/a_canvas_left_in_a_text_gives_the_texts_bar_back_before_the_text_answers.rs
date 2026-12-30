use super::*;

/// A text keeps its bars while a canvas in it has its frame, so they are there again as that is
/// left, however late the text answers.
#[test]
fn a_canvas_left_in_a_text_gives_the_texts_bar_back_before_the_text_answers() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    let inside = add_a_canvas_to_a_text(&mut host);
    dock_its_tools(&mut host, &inside, "beside.left");
    let page = host.place("Pane \"Text\"");
    let bar = (page.0, 672.0, page.2, 48.0);
    let drawn = |host: &mut HostTest| Shot::of(host, 1100.0).within(bar).collect::<Vec<_>>();
    let left = drawn(&mut host);
    host.click(&inside);
    host.run(&["settle"]);
    let entered = drawn(&mut host);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "hold", "be3.text"]);
    let beneath = format!("{:.0},{:.0}", page.0 + 300.0, 600.0);
    host.run(&["--no-settle", "click", &beneath]);
    let frames: Vec<_> = (0..3).map(|_| drawn(&mut host)).collect();
    host.run(&["--no-settle", "hold", "off"]);
    host.run(&["step", "off"]);
    assert!(
        entered != left,
        "the canvas's tools take the place of the text's"
    );
    assert!(
        frames.iter().all(|frame| *frame == left),
        "the text's are back"
    );
    host.close();
}
