use super::*;

/// A canvas entered in one that is itself in a text shows its tools in place of the other's, which
/// that keeps but neither draws beneath nor tells of.
#[test]
fn a_canvas_in_a_canvas_in_a_text_shows_one_set_of_tools() {
    let mut host = HostTest::start(Options::default());
    let inside = add_a_canvas_to_a_text(&mut host);
    host.click(&inside);
    host.wait("GenericContainer #infinite-canvas.dock at");
    add_to_canvas(&mut host, "Canvas");
    // The canvases with the text's whole page to draw in, and the sets of tools.
    let shown = |host: &mut HostTest| {
        let tree = host.tree();
        let text = tree
            .lines()
            .find_map(|line| line.split_once("Pane \"Text\""));
        let (_, page) = text.expect("the text is there");
        let whole = tree
            .lines()
            .filter(|line| line.contains("Pane \"Canvas\"") && line.ends_with(page));
        (
            whole.count(),
            tree.matches("#infinite-canvas.dock at").count(),
        )
    };
    assert_eq!(shown(&mut host), (1, 1));
    let card = host.place("GenericContainer #infinite-canvas.entity.");
    let inside = format!("{:.0},{:.0}", card.0 + card.2 / 2.0, card.1 + card.3 * 0.6);
    host.click(&inside);
    host.run(&["settle"]);
    assert_eq!(shown(&mut host), (2, 1));
    host.close();
}
