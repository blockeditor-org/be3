use super::*;

/// More frames than the slide takes.
const SLIDE: usize = 40;

/// The first swipe after a restart, to a document whose app sends nothing (`hold`).
#[test]
fn on_a_phone_a_document_swiped_to_before_it_opened_is_named_while_it_is_held() {
    let mut host = HostTest::start(Options::default());
    notes_and_first_in_a_tab_on_a_phone(&mut host, "Canvas");
    host.synced();
    host.restart_on_a_phone("Toolbar \"Notes tools\"");
    host.run(&["hold", "be3.infinite-canvas"]);

    let bar = host.place("#dock.stack");
    let (left, top, width, height) = host.place("#dock.switch");
    let (from, y) = (left + width - 8.0, top + height / 2.0);
    host.run(&["touch", "down", &format!("0={from},{y}")]);
    for swiped in [40.0, 140.0, 240.0] {
        host.run(&[
            "--no-settle",
            "touch",
            "move",
            &format!("0={},{y}", from - swiped),
        ]);
    }
    // Held for longer than any page is waited for.
    host.run(&["--no-settle", "pause", "600"]);
    host.gone("ProgressIndicator \"Opening\"");
    host.record_frame();
    host.run(&["--no-settle", "touch", "up"]);
    let says_it_loads = (0..SLIDE).any(|_| {
        host.run(&["--no-settle", "pause", "16"]);
        host.tree().contains("ProgressIndicator \"Opening\"")
    });
    assert!(says_it_loads, "once it rests");
    assert_eq!(host.place("#dock.stack"), bar, "with no menu yet");
    assert_eq!(host.place("#dock.switch").1, top);
    host.record_frame();
    host.run(&["hold", "off"]);
    host.gone("ProgressIndicator \"Opening\"");
    host.wait("Button \"First\"");
    assert_eq!(host.place("#dock.stack"), bar);
    assert_eq!(host.place("#dock.switch").1, top);
    host.snapshot("on_a_phone_a_document_swiped_to_before_it_opened_is_named_while_it_is_held");
    host.close();
}
