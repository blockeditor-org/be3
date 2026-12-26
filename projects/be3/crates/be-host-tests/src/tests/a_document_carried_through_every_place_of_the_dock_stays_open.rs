use super::*;

/// Every editor open, as `drive running` lists it: its app, its block and its instance.
fn running(host: &mut HostTest) -> Vec<String> {
    let mut running: Vec<String> = host.run(&["running"]).lines().map(str::to_owned).collect();
    running.sort_unstable();
    running
}

/// The bytes the apps answered as each of their editors opened, which grow with each.
fn opened(host: &HostTest) -> u64 {
    let opens = be_sdk_api::app::METHODS
        .iter()
        .find(|method| method.name.ends_with("#editor.new"))
        .expect("an app opens its editors");
    let sent = host.sent().into_iter();
    sent.filter(|((_, method), _)| *method == Some(opens.id))
        .map(|(_, bytes)| bytes)
        .sum()
}

/// Carries `tab` to the point `across` and `down` of `over`, each a share of its size.
fn carry(host: &mut HostTest, tab: &str, over: &str, (across, down): (f32, f32)) {
    let (x, y, width, height) = host.place(over);
    let to = format!("{:.0},{:.0}", x + width * across, y + height * down);
    host.run(&["down", tab]);
    host.run(&["move", &to]);
    host.pause(1000);
    host.run(&["up"]);
    host.pause(1000);
    host.run(&["settle"]);
}

/// A document moves by a change of the one dock's tree (projects/be3/guides/beui/docking.md, Tabs that
/// hold documents), so a text and a canvas stay open, with the caret and the zoom they had, in every place: a
/// tab of their own, in another's, split in it, split beside all tabs, and in a window.
#[test]
fn a_document_carried_through_every_place_of_the_dock_stays_open() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Pan and Zoom");
    host.wait("#pan_zoom.card.4");
    add_to_my_files(&mut host, "Canvas");
    host.click("#editor.zoom_in");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("onetwo");
    host.run(&["key", "Left", "Left", "Left"]);
    host.run(&["click", "#dock.grip.editors", "right"]);
    host.run(&["click", "MenuItemCheckBox \"Locked\""]);
    host.run(&["settle"]);
    let before = (running(&mut host), opened(&host));

    let canvas = "Tab \"Canvas\"".to_owned();
    // The text's tab is named by its line, which grows.
    let named = |typed: usize| format!("Tab \"one{}two\"", "+".repeat(typed));
    let (words, stage) = ("#text.surface", "#infinite-canvas.canvas");
    let mut typed = 0;
    let kept = |host: &mut HostTest, place: &str, typed: &mut usize| {
        assert_eq!((running(host), opened(host)), before, "{place}: still open");
        if host.shown(stage) {
            assert!(host.shown("Button \"125%\" #editor.zoom"), "{place}: zoom");
        }
        if host.shown(words) {
            host.run(&["a11y", "MultilineTextInput", "focus"]);
            host.type_text("+");
            *typed += 1;
            host.wait(&format!(
                "MultilineTextInput value=\"one{}two\"",
                "+".repeat(*typed)
            ));
            host.wait(&named(*typed));
        }
    };
    host.click(&canvas);
    for (place, carries_text, over, at) in [
        ("the text in the canvas's tab", true, stage, (0.5, 0.5)),
        ("the text split in it", true, words, (0.7, 0.95)),
        ("the canvas split in it", false, words, (0.8, 0.5)),
        ("the text beside all tabs", true, stage, (0.99, 0.5)),
        ("the canvas in the text's tab", false, words, (0.5, 0.5)),
        ("the canvas beside all tabs", false, stage, (0.01, 0.5)),
    ] {
        let tab = if carries_text {
            named(typed)
        } else {
            canvas.clone()
        };
        carry(&mut host, &tab, over, at);
        kept(&mut host, place, &mut typed);
    }
    for tab in [named(typed), canvas] {
        host.run(&["click", &tab, "right"]);
        host.run(&["click", "MenuItem \"Pop out into a window\""]);
        host.pause(1000);
        kept(&mut host, "in a window", &mut typed);
    }
    assert_eq!(typed, 7, "the text was typed in wherever it showed");
    host.close();
}
