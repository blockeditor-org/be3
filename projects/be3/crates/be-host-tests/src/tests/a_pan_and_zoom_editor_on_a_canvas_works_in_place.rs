use super::*;

const ARTWORK: &str = "#pan_zoom.card.4";
const CARD: &str = "GenericContainer #infinite-canvas.entity.";

#[test]
fn a_pan_and_zoom_editor_on_a_canvas_works_in_place() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Pan and Zoom");
    host.wait(ARTWORK);
    host.run(&["settle"]);
    let inside = |host: &mut HostTest| {
        let (x, y, width, height) = host.place(ARTWORK);
        format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0)
    };
    let at = inside(&mut host);
    host.run(&["click", &at]);
    host.run(&["settle"]);
    let (card, artwork) = (host.place(CARD), host.place(ARTWORK));
    host.snapshot("a_pan_and_zoom_editor_on_a_canvas_works_in_place");

    // The wheel over it is the canvas's, which carries it along as it is.
    host.run(&["wheel", &at, "2"]);
    let (panned, inner) = (host.place(CARD), host.place(ARTWORK));
    assert!(panned.1 < card.1, "from {card:?} to {panned:?}");
    assert_eq!(inner.1 - artwork.1, panned.1 - card.1);

    host.run(&["keydown", "ctrl"]);
    host.run(&["wheel", &at, "-2"]);
    host.run(&["keyup", "ctrl"]);
    let (zoomed, larger) = (host.place(CARD), host.place(ARTWORK));
    let by = zoomed.2 / panned.2;
    assert!(by > 1.1, "from {panned:?} to {zoomed:?}");
    assert!(
        (larger.2 / inner.2 - by).abs() < 0.02,
        "from {inner:?} to {larger:?}, by {by}"
    );
    host.close();
}
