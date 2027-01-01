use super::*;

const ANSWER: &str = "Button \"Answer\"";

/// Has the editor of the tab shown ask, and lets what it says slide in.
fn ask(host: &mut HostTest) {
    host.click("#block-debug.notice");
    host.pause(1000);
}

fn offers(host: &mut HostTest) -> usize {
    host.tree().matches(ANSWER).count()
}

/// The two editors say the same words, which are of different blocks.
#[test]
fn what_editors_have_the_root_say_is_said_once_for_each_and_answered_to_the_one_that_said_it() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        add_to_my_files(&mut host, "Text");
        host.click("#text.surface");
        host.type_text(name);
        host.run(&["settle"]);
        host.run(&["click", &format!("TreeItem \"{name}\""), "right"]);
        host.click("#file-tree.more");
        host.click("#file-tree.open-with");
        host.click("MenuItem \"Debug view\"");
        host.wait("#block-debug.notice");
        ask(&mut host);
        ask(&mut host);
        if name == "One" {
            assert_eq!(offers(&mut host), 1, "said again it takes its own place");
        }
    }
    assert_eq!(offers(&mut host), 2, "each editor's own");
    host.wait("Notice, 0 answered");

    // The newest is the lowest.
    let tree = host.tree();
    let newest = tree.lines().rfind(|line| line.contains(ANSWER));
    let at = newest.and_then(|line| line.split(" at ").nth(1)?.split(' ').next());
    let (x, y) = at
        .and_then(|at| at.split_once(','))
        .expect("it lies somewhere");
    let inside = |at: &str| at.parse::<f32>().expect("a coordinate") + 4.0;
    host.run(&["click", &format!("{},{}", inside(x), inside(y))]);
    host.wait("Notice, 1 answered");
    host.pause(1000);
    assert_eq!(offers(&mut host), 1, "taken, it goes");
    host.close();
}
