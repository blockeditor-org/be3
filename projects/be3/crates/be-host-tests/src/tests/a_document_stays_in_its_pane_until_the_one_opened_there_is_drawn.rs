use super::*;

/// A canvas opened where a text shows sends nothing yet (`hold`): the text is still seen there,
/// under the canvas's tab, for a moment, after which the pane shows what there is of the canvas.
#[test]
fn a_document_stays_in_its_pane_until_the_one_opened_there_is_drawn() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.click("Button \"Close tab\"");
    host.gone("Tab \"Canvas\"");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("A line of the text.");
    host.run(&["settle"]);
    host.run(&["step", "on"]);
    host.run(&["hold", "be3.infinite-canvas"]);
    host.run(&["--no-settle", "click", "TreeItem \"Canvas\""]);
    host.wait("Tab \"Canvas\"");
    for frame in 0..6 {
        let tree = host.tree();
        assert!(
            tree.contains("#text.surface") && tree.contains("#text.format"),
            "the text is there whole, frame {frame}:\n{tree}"
        );
        host.run(&["--no-settle", "pause", "16"]);
    }
    host.record_frame();
    host.run(&["--no-settle", "pause", "300"]);
    host.gone("#text.surface");
    host.gone("#text.format");
    host.record_frame();
    host.run(&["hold", "off"]);
    host.run(&["step", "off"]);
    host.run(&["settle"]);
    host.snapshot("a_document_stays_in_its_pane_until_the_one_opened_there_is_drawn");
    host.close();
}
