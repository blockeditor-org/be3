use super::*;

const PANE: &str = "Pane \"Checklist\"";

#[test]
pub(super) fn a_checklist_on_a_canvas_works_in_place_and_zooms_with_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Checklist");
    host.wait(PANE);
    host.wait("#checklist.add");
    let pane = host.place(PANE);
    let button = host.place("#checklist.add");
    host.crop("#infinite-canvas.canvas");
    host.record();

    let clicked = host.click("#editor.zoom_in");
    let zoomed = host.place(PANE);
    if zoomed == pane {
        let state = host.run(&["state"]);
        let again = host.place(PANE);
        host.run(&["settle"]);
        let settled = host.place(PANE);
        let button_again = host.place("#checklist.add");
        let message = format!("DBG stale zoom: click {clicked}\nstate:\n{state}\nplace again {again:?}, after settle {settled:?}, button {button:?} -> {zoomed_button_dbg:?} -> {button_again:?}", zoomed_button_dbg = host.place("#checklist.add"));
        host.fail(&message);
        #[allow(unreachable_code)]
        let after_tree = host.tree();
        let pick = |tree: &str| tree.lines().filter(|l| l.contains("zoom") || l.contains("Checklist") || l.contains("canvas") || l.contains("busy") || l.contains("settled")).map(|l| l.to_owned()).collect::<Vec<_>>().join("\n");
        panic!("DBG zoom did nothing; click said:\n{clicked}\nafter:\n{}\nfull:\n{after_tree}", pick(&after_tree));
    }
    let zoomed_button = host.place("#checklist.add");
    let zoom = zoomed.2 / pane.2;
    assert!(
        zoom > 1.1,
        "zooming in grows the checklist, from {pane:?} to {zoomed:?}"
    );
    assert!(
        (zoomed_button.2 / button.2 - zoom).abs() < 0.05,
        "its content grows with it rather than laying out again, from {button:?} to {zoomed_button:?}"
    );
    host.click("#editor.zoom_out");

    host.run(&["move", "#checklist.draft"]);
    host.record();

    host.click("#checklist.draft");
    host.type_text("buy milk");
    host.click("#checklist.add");
    host.wait("CheckBox \"buy milk\"");
    host.wait("#infinite-canvas.dock");
    assert_eq!(
        host.place(PANE),
        pane,
        "the checklist stays where it is on the canvas"
    );
    host.snapshot("a_checklist_on_a_canvas_works_in_place_and_zooms_with_it");
    host.close();
}
