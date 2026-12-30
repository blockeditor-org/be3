use super::*;

/// A canvas switched to shows its page in every frame, though it draws late (`present late`) and
/// has another size than when it last showed, its tools having moved meanwhile: its last picture
/// stands there from the first.
#[test]
fn a_canvas_switched_to_is_there_from_the_first_frame() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.run(&["settle"]);
    let (x, y, width, height) = host.place("TreeItem \"Canvas\"");
    let first = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    add_to_my_files(&mut host, "Canvas");
    host.run(&["settle"]);
    host.click("#infinite-canvas.dock.grip");
    host.click("#grip.dock.bar.beside.left");
    host.run(&["settle"]);
    let page = host.place("Pane \"Canvas\"");
    let middle = (page.0 + 200.0, page.1 + 200.0, 200.0, 100.0);
    // Its dots lie elsewhere at another size, so this goes by the colours there.
    let of = |shot: &Shot| {
        shot.within(middle)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let before = of(&Shot::of(&mut host, 1100.0));
    assert!(before.len() > 1, "a canvas is dotted: {before:?}");
    for (at, frame) in frames_after_a_press(&mut host, &first).iter().enumerate() {
        assert_eq!(of(frame), before, "the page is not there in frame {at}");
    }
    host.close();
}
