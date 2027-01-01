use super::*;

/// A text is carried over the side of a canvas, under it, with Alt to where it would float
/// in a window, along there, and back. Its app lays out its tool bar for each place, but never its page,
/// which has another size only once it is dropped.
#[test]
fn a_document_carried_between_two_openings_and_a_window_is_laid_out_once() {
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    // The Apps button.
    host.click("52,700");
    host.click("#desktop.apps.sessions.new");
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    // Locked, the documents' area lets none of them out into a window.
    host.run(&["click", "#dock.grip.joined:2/editors", "right"]);
    host.run(&["click", "MenuItemCheckBox \"Locked\""]);
    host.click("#text.surface");
    host.type_text("Shopping");
    host.pause(1000);
    let size = |host: &mut HostTest| {
        let page = host.place("#text.surface");
        (page.2, page.3)
    };
    let before = size(&mut host);

    let tab = host.place("Tab \"Shopping\"");
    host.run(&["down", "Tab \"Shopping\""]);
    host.run(&["move", &format!("{},{}", tab.0 + 60.0, tab.1 + 40.0)]);
    host.pause(1000);
    let carried = |host: &mut HostTest, to: &str| {
        host.run(&["frames"]);
        host.run(&["move", to]);
        host.pause(1000);
        assert_eq!(size(host), before, "as large as it was, at {to}");
        host.place("#dock.drop")
    };
    let side = carried(&mut host, "1000,400");
    let below = carried(&mut host, "680,630");
    host.run(&["keydown", "Alt"]);
    let window = carried(&mut host, "700,400");
    let said = host.place("#workspace.lost");
    let bar = host.place("#editor.zoom_bar");
    assert!(
        bar.1 >= said.1 + said.3,
        "the bars of the canvas shown meanwhile keep below what is said of it: {bar:?}, {said:?}"
    );
    host.snapshot("a_carried_document_is_seen_in_the_window_it_would_float_in");
    let drawn = |host: &mut HostTest| {
        let frames = host.run(&["frames"]);
        let line = frames.lines().find(|line| line.starts_with("be3.text: "));
        line.and_then(|line| line.split(' ').nth(1)?.parse::<u32>().ok())
            .unwrap_or_default()
    };
    // Moved along, the window has the size it had, so its app draws only its caret, as at rest.
    let along = carried(&mut host, "740,400");
    let moved = drawn(&mut host);
    host.pause(1000);
    assert_eq!(moved, drawn(&mut host));
    assert_eq!(along, (window.0 + 40.0, window.1, window.2, window.3));
    host.run(&["keyup", "Alt"]);
    let again = carried(&mut host, "680,630");
    assert_eq!(again, below);
    assert!(side.2 < below.2, "{side:?}, {below:?}");

    host.run(&["move", "1000,400"]);
    host.pause(1000);
    host.run(&["up"]);
    host.pause(1000);
    let after = size(&mut host);
    assert!(after.0 < before.0, "{after:?} in half of {before:?}");
    host.close();
}
