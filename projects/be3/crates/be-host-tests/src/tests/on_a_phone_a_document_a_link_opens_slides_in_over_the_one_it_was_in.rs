use super::*;

/// Where `target` starts across the window.
fn left(tree: &str, target: &str) -> Option<f32> {
    let line = tree.lines().find(|line| line.contains(target))?;
    line.split(" at ").nth(1)?.split(',').next()?.parse().ok()
}

/// Notes links to First and Second. Following the first makes its tab one of several and following
/// the second adds to it. Each slides in over Notes, and until its app has drawn it (`present late`
/// holds each picture back a frame) none of its tools show.
#[test]
fn on_a_phone_a_document_a_link_opens_slides_in_over_the_one_it_was_in() {
    let mut host = HostTest::start(Options::default());
    let mut urls = Vec::new();
    for name in ["First", "Second", "Notes"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
        if name != "Notes" {
            let menu = row_menu(&mut host, name);
            host.click(&menu);
            host.click("MenuItem \"Copy\"");
            let copied = host.run(&["clipboard"]);
            urls.extend(copied.split_whitespace().last().map(str::to_owned));
        }
    }
    host.click("TreeItem \"Notes\"");
    host.click("#text.surface");
    for url in &urls {
        host.type_text(&format!(" {url}"));
    }
    host.synced();
    for name in ["First", "Second"] {
        host.run(&["click", &format!("Tab \"{name}\""), "right"]);
        host.click("MenuItem \"Close tab\"");
        host.gone(&format!("Tab \"{name}\""));
    }
    host.become_a_phone("390x844");

    for (at, name) in ["First", "Second"].into_iter().enumerate() {
        let open = format!("#text.embed.{at}.open");
        host.click(&format!("Label value=\" {name} \""));
        host.wait(&open);
        host.run(&["present", "late"]);
        host.run(&["step", "on"]);
        host.run(&["--no-settle", "click", &open]);
        let mut lefts = Vec::new();
        let mut bare = 0;
        for frame in 0..20 {
            host.record_frame();
            let tree = host.tree();
            let title = format!("Label value=\"{name}\"");
            let tools = format!("Toolbar \"{name} tools\"");
            let titled = tree.contains(&title);
            bare += usize::from(titled && !tree.contains(&tools));
            // What the opened page says above its text of the places it is in.
            lefts.extend(left(&tree, "Label value=\"Linked block\""));
            match frame < 5 {
                true => host.run(&["state"]),
                false => host.run(&["--no-settle", "pause", "16"]),
            };
        }
        assert!(bare > 0, "{name} is bare until its app has drawn it");
        assert!(lefts.first() > Some(&390.0), "{name} comes in: {lefts:?}");
        assert!(lefts.last() < Some(&60.0), "{name} is there: {lefts:?}");
        assert!(lefts.is_sorted_by(|one, next| one >= next), "{lefts:?}");
        host.run(&["step", "off"]);
        host.run(&["present", "now"]);
        host.pause(600);
        host.wait(&format!("Toolbar \"{name} tools\""));
        host.run(&["back"]);
        host.pause(600);
        host.wait("Toolbar \"Notes tools\"");
    }
    host.close();
}
