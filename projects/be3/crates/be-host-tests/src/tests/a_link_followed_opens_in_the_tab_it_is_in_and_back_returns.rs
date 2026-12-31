use super::*;

/// The tabs in the tree, a selected one with a star.
fn open_tabs(host: &mut HostTest) -> Vec<String> {
    let tree = host.tree();
    let lines = tree.lines().filter_map(|line| {
        let (name, rest) = line.trim().strip_prefix("Tab \"")?.split_once('"')?;
        let shown = rest.starts_with(" selected");
        Some(format!("{name}{}", if shown { "*" } else { "" }))
    });
    lines.filter(|tab| !tab.starts_with("My files")).collect()
}

/// Presses the link to Source in Notes and opens it.
fn follow(host: &mut HostTest) {
    host.click("Label value=\" Source \"");
    host.click("#text.embed.0.open");
    host.pause(600);
    host.gone("#text.embed.0.open");
}

/// Notes names Source, which is closed, then in the same tab, then in a tab of its own; each time
/// wide and as a phone, where back returns to Notes and leaves Source open.
#[test]
fn a_link_followed_opens_in_the_tab_it_is_in_and_back_returns() {
    let mut host = HostTest::start(Options::default());
    for name in ["Source", "Notes"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    let menu = row_menu(&mut host, "Source");
    host.click(&menu);
    host.click("MenuItem \"Copy\"");
    let copied = host.run(&["clipboard"]);
    let url = copied.split_whitespace().last().expect("a URL").to_owned();
    host.click("TreeItem \"Notes\"");
    host.click("#text.surface");
    host.type_text(&format!(" {url}"));
    host.synced();

    let close = |host: &mut HostTest| {
        host.run(&["click", "Tab \"Source\"", "right"]);
        host.click("#dock.tab.close");
        host.wait("Tab \"Notes\" selected");
        assert_eq!(open_tabs(host), ["Notes*"]);
    };
    close(&mut host);
    follow(&mut host);
    let together = ["Source +1*", "Notes", "Source*"];
    assert_eq!(
        open_tabs(&mut host),
        together,
        "closed, it opens in the tab"
    );
    host.key("ctrl+PageUp");
    host.wait("Tab \"Notes +1\" selected");
    follow(&mut host);
    assert_eq!(open_tabs(&mut host), together, "it is shown where it is");
    host.run(&["click", "Tab \"Source +1\"", "right"]);
    host.click("MenuItem \"Separate documents\"");
    host.click("Tab \"Notes\"");
    host.wait("Tab \"Notes\" selected");
    follow(&mut host);
    let apart = ["Notes", "Source*"];
    assert_eq!(
        open_tabs(&mut host),
        apart,
        "in its own tab, it stays there"
    );
    close(&mut host);

    let phone = |host: &mut HostTest, narrow: bool| {
        host.run(&["resize", if narrow { "390x844" } else { "1100x720" }]);
        host.run(&["settle"]);
    };
    for held in ["closed", "in the tab", "in another tab"] {
        if held == "in another tab" {
            phone(&mut host, false);
            host.run(&["click", "Tab \"Notes +1\"", "right"]);
            host.click("MenuItem \"Separate documents\"");
            host.click("Tab \"Notes\"");
        }
        phone(&mut host, true);
        host.wait("Toolbar \"Notes tools\"");
        follow(&mut host);
        host.wait("Toolbar \"Source tools\"");
        host.run(&["back"]);
        host.pause(600);
        host.wait("Toolbar \"Notes tools\"");
        phone(&mut host, false);
        let there: &[&str] = match held {
            "in another tab" => &["Notes*", "Source"],
            _ => &["Notes +1*", "Notes*", "Source"],
        };
        assert_eq!(open_tabs(&mut host), there, "{held}, once back returned");
    }

    // Back to the files takes what the link brought with the document it was in.
    close(&mut host);
    host.run(&["click", "Tab \"Notes\"", "right"]);
    host.click("#dock.tab.close");
    host.gone("Tab \"Notes\"");
    phone(&mut host, true);
    goes_into(&mut host, "My files");
    let row = file_row(&mut host, "Notes");
    host.click(&row);
    host.wait("Toolbar \"Notes tools\"");
    host.pause(600);
    follow(&mut host);
    host.wait("Toolbar \"Source tools\"");
    host.run(&["back"]);
    host.pause(600);
    host.wait("Toolbar \"Notes tools\"");
    host.run(&["back"]);
    host.pause(600);
    host.gone("Toolbar \"Notes tools\"");
    phone(&mut host, false);
    assert_eq!(open_tabs(&mut host), Vec::<String>::new());
    host.close();
}
