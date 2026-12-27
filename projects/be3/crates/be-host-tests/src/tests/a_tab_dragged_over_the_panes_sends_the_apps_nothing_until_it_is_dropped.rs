use super::*;

/// While a tab is dragged, the panes part for it with what they show as it was: no app lays out
/// or draws for where its pane is on the way, and once the tab is dropped, each does for where it
/// comes to rest, though the panes have yet to spring there.
#[test]
fn a_tab_dragged_over_the_panes_sends_the_apps_nothing_until_it_is_dropped() {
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

    host.run(&["frames"]);
    for at in ["1085,400", "700,700", "275,400", "1085,400"] {
        host.run(&["move", at]);
        host.pause(1000);
    }
    assert_eq!(
        stepped(&mut host),
        Vec::<String>::new(),
        "nothing on the way"
    );

    // Put down, it glides back over them.
    host.run(&["frames"]);
    host.key("Escape");
    host.pause(1000);
    assert_eq!(
        stepped(&mut host),
        Vec::<String>::new(),
        "nothing on the way back"
    );
    host.run(&["up"]);

    // Put down along its own bar, what is beside it, the canvas shown, makes room for it again.
    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", "900,30"]);
    host.pause(1000);
    host.run(&["frames"]);
    host.key("Escape");
    host.pause(1000);
    assert_eq!(
        stepped(&mut host),
        Vec::<String>::new(),
        "nothing as the tabs make room"
    );
    host.run(&["up"]);
    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", "700,300"]);

    // Dropped with the panes still on their way from another place.
    host.run(&["move", "275,400"]);
    host.pause(50);
    host.run(&["up"]);
    host.run(&["settle"]);
    host.run(&["frames"]);
    host.pause(100);
    // The text hears of the pointer, which it opens under, and of the keyboard, which its pane
    // gives it, and the workspace draws what it shows then.
    let mut stepped = stepped(&mut host);
    stepped.retain(|app| app != "be3.text" && app != "be3.workspace-ui");
    assert_eq!(stepped, Vec::<String>::new(), "nothing as it springs there");
    host.pause(1000);
    let rested = host.place("#infinite-canvas.canvas");
    assert_eq!(rested.3, 680.0, "beside the text: {rested:?}");
    assert!(rested.2 < 500.0, "beside the text: {rested:?}");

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
    let taken = steps(&mut host);
    assert!(taken <= 15, "nothing as it glides back: {taken}");
    host.close();
}

/// How many steps the apps ran since the frames were last asked for.
fn steps(host: &mut HostTest) -> u64 {
    let frames = host.run(&["frames"]);
    let apps = frames.lines().filter_map(|line| line.strip_prefix("be3."));
    let count = |app: &str| {
        app.split_once(": ")?
            .1
            .split(' ')
            .next()?
            .parse::<u64>()
            .ok()
    };
    apps.filter_map(count).sum()
}
