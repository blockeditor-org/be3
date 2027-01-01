use super::*;

/// What `drive state` says of the caret and the keyboard on the screen, and what has the focus.
fn typing(host: &mut HostTest) -> Vec<String> {
    let state = host.run(&["state"]);
    let asks = state.lines().filter(|line| line.contains("keyboard"));
    let tree = host.tree();
    let focused = tree.lines().filter(|line| line.contains(" focused"));
    asks.chain(focused)
        .map(|line| line.trim().to_owned())
        .collect()
}

/// A page picked from the switcher has the focus as one opened from the files does: a text its caret
/// too, but the keyboard on the screen comes only by a tap into the text, whether or not it was
/// there before.
#[test]
fn on_a_phone_a_page_picked_from_the_switcher_opens_as_from_the_files() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    for name in ["Text", "Canvas"] {
        open_add_to_my_files(&mut host);
        host.wait("#picker.page");
        host.pause(600);
        let kind = kind_of_block(&mut host, name);
        host.run(&["tap", &kind]);
        host.pause(600);
        host.wait(format!("Pane \"{name}\"").as_str());
        host.run(&["back"]);
        host.pause(600);
    }
    goes_into(&mut host, "My files");
    let mut from_the_files = Vec::new();
    for name in ["Text", "Canvas"] {
        let row = file_row(&mut host, name);
        host.run(&["tap", &row]);
        host.pause(600);
        host.wait(format!("Pane \"{name}\"").as_str());
        from_the_files.push(typing(&mut host));
        host.run(&["tap", "#dock.switch"]);
        host.pause(600);
        host.run(&["tap", "Button \"My files\" #dock.switcher.tab."]);
        host.pause(600);
        host.wait("Pane \"Files\"");
    }
    let shown = |typing: &[String]| typing.iter().any(|line| line.contains("keyboard shown"));
    assert!(!from_the_files.iter().any(|typing| shown(typing)));
    for tapped in [false, true] {
        for (tab, name, before) in [(4, "Text", 0), (5, "Canvas", 1), (4, "Text", 0)] {
            host.run(&["tap", "#dock.switch"]);
            host.pause(600);
            host.run(&["tap", &format!("#dock.switcher.tab.{tab}")]);
            host.pause(600);
            host.wait(format!("Pane \"{name}\"").as_str());
            let picked = typing(&mut host);
            assert_eq!(
                picked, from_the_files[before],
                "{name}, tapped before: {tapped}"
            );
            if tapped && name == "Text" {
                host.run(&["tap", "MultilineTextInput"]);
                assert!(shown(&typing(&mut host)), "a tapped text opens it");
            }
        }
    }
    host.close();
}
