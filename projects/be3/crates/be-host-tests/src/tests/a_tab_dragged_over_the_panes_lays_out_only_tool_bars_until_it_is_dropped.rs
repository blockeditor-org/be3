use super::*;

/// While a tab is dragged, the panes part for it with the pages they show as they were, and their
/// tool bars as they come to rest: no app lays out or draws for where its pane is on the way, and
/// once the tab is dropped, each does for where it comes to rest, though the panes have yet to
/// spring there.
#[test]
fn a_tab_dragged_over_the_panes_lays_out_only_tool_bars_until_it_is_dropped() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    // Lifted first, as a hand lifts it: the canvas hangs its menu from its tab, whose title is
    // wider where it would hold both.
    let tab = host.place("Tab \"Text\"");
    let beside = format!("{},{}", tab.0 + tab.2 / 2.0 + 10.0, tab.1 + tab.3 / 2.0);
    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", &beside]);
    host.run(&["move", "700,300"]);
    host.pause(1000);

    let sizes = |host: &mut HostTest| {
        ["#infinite-canvas.canvas", "#text.surface"].map(|page| {
            let (.., width, height) = host.place(page);
            (width, height)
        })
    };
    host.run(&["move", "1085,400"]);
    host.pause(1000);
    let before = sizes(&mut host);
    host.run(&["frames"]);
    for at in ["700,700", "275,400", "1085,400"] {
        host.run(&["move", at]);
        host.pause(1000);
        bars_laid_out(stepping(&mut host), at);
        assert_eq!(sizes(&mut host), before, "at {at}");
        host.run(&["frames"]);
    }

    // Put down, it glides back over them.
    host.run(&["frames"]);
    host.key("Escape");
    host.pause(1000);
    bars_laid_out(stepping(&mut host), "on the way back");
    host.run(&["up"]);

    // Put down along its own bar, what is beside it, the canvas shown, makes room for it again.
    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", &format!("900,{}", tab.1 + tab.3 / 2.0)]);
    host.pause(1000);
    host.run(&["frames"]);
    host.key("Escape");
    host.pause(1000);
    // The text has the keyboard again: its caret blinks, and it hears that its tab is back.
    for (app, steps) in stepping(&mut host) {
        assert!(
            app == "be3.text" && steps <= 3,
            "{app} stepped {steps} times as the tabs make room"
        );
    }
    host.run(&["up"]);
    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", "700,300"]);

    // Dropped with the panes still on their way from another place.
    host.run(&["move", "275,400"]);
    host.pause(50);
    host.run(&["up"]);
    host.run(&["settle"]);
    host.run(&["frames"]);
    host.pause(350);
    // Each is laid out where it comes to rest, its tool bars with it, before this.
    assert_eq!(stepping(&mut host), [], "nothing as they spring there");
    host.pause(1000);
    let rested = host.place("#infinite-canvas.canvas");
    assert_eq!(rested.3, 690.0, "beside the text: {rested:?}");
    assert!(rested.2 < 500.0, "beside the text: {rested:?}");

    // Narrower, where the text's tools have less than all their room: they are laid out for where
    // the pane comes to rest too.
    host.run(&["resize", "1080x720"]);
    host.pause(1000);
    host.run(&["down", "Tab \"Canvas\""]);
    host.run(&["move", "600,300"]);
    host.run(&["move", "275,400"]);
    host.pause(50);
    host.run(&["up"]);
    host.run(&["settle"]);
    host.run(&["frames"]);
    host.pause(350);
    assert_eq!(stepping(&mut host), [], "nothing as they spring there");
    host.pause(1000);
    let text = host.place("Pane \"Text\"");
    let canvas = host.place("Pane \"Canvas\"");
    assert!(
        text.2 < 420.0 && canvas.0 < text.0,
        "after the canvas: {text:?}, {canvas:?}"
    );
    host.run(&["resize", "1100x720"]);
    host.pause(1000);

    // Put down where the panes had not parted for it, it alone glides.
    host.run(&["down", "Tab \"Canvas\""]);
    host.run(&["move", "400,500"]);
    host.pause(1000);
    host.run(&["move", "950,300"]);
    host.pause(1000);
    host.run(&["frames"]);
    host.key("Escape");
    host.pause(1000);
    // The canvas hears that its tab is back, and where it comes to rest.
    let steps = stepping(&mut host);
    let taken: u64 = steps.iter().map(|(_, steps)| steps).sum();
    assert!(taken <= 15, "nothing as it glides back: {steps:?}");
    host.close();
}

/// How many steps each app ran since the frames were last asked for.
fn stepping(host: &mut HostTest) -> Vec<(String, u64)> {
    let frames = host.run(&["frames"]);
    let apps = frames.lines().filter(|line| line.starts_with("be3."));
    let count = |line: &str| {
        let (app, ran) = line.split_once(": ")?;
        Some((app.to_owned(), ran.split(' ').next()?.parse().ok()?))
    };
    apps.filter_map(count).collect()
}

/// The tool bars of the canvas, and of the text where it would land, are laid out for where their panes
/// come to rest. Each app hears of it a few times as its bars go from one place to the next, and out of the
/// window on the way, not in each of the 60 frames the panes move in; no other app draws.
fn bars_laid_out(steps: Vec<(String, u64)>, at: &str) {
    for (app, steps) in steps.into_iter().filter(|(app, _)| app != "be3.stack") {
        let told = ["be3.infinite-canvas", "be3.text", "be3.workspace-ui"].contains(&app.as_str());
        assert!(told && steps <= 6, "{app} stepped {steps} times at {at}");
    }
}
