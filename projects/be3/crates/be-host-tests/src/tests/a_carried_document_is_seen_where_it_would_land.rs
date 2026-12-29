use super::*;

/// A text its person types in is carried out of the pane it shares with a canvas: it is seen where it
/// would land, its bar along the edge there, and the canvas in the pane it leaves. Carried on over the
/// middle of the canvas and under it, the canvas keeps its bars, and the text the keyboard.
#[test]
fn a_carried_document_is_seen_where_it_would_land() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Shopping");
    let lift = |host: &mut HostTest| {
        host.run(&["down", "Tab \"Shopping\""]);
        let tab = host.place("Tab \"Shopping\"");
        host.run(&["move", &format!("{},{}", tab.0 + 60.0, tab.1 + 40.0)]);
    };

    lift(&mut host);
    host.run(&["move", "1000,400"]);
    host.pause(1200);
    let canvas = host.place("Pane \"Canvas\"");
    let opening = host.place("#dock.drop");
    assert!(
        canvas.0 + canvas.2 <= opening.0,
        "the canvas, {canvas:?}, is seen beside the opening, {opening:?}"
    );
    host.snapshot("a_carried_document_is_seen_beside_the_one_it_was_shown_over");
    host.run(&["up"]);
    host.pause(1500);

    lift(&mut host);
    host.run(&["move", "470,400"]);
    host.pause(1200);
    host.run(&["move", "470,660"]);
    host.pause(1200);
    let zoom = host.place("#editor.zoom_in");
    let opening = host.place("#dock.drop");
    assert!(
        zoom.1 < opening.1,
        "the canvas has its bars, {zoom:?}, over the opening, {opening:?}"
    );
    host.snapshot("a_carried_document_is_seen_under_the_one_it_was_carried_over");
    host.run(&["up"]);
    host.pause(1500);
    host.type_text("!");
    host.wait("Tab \"Shopping!\"");
    host.close();
}
