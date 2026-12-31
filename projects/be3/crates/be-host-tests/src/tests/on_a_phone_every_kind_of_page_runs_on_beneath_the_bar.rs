use super::*;

/// What each kind of page is called in the menu that adds it, and its painting's name.
const KINDS: [(&str, &str); 5] = [
    ("Checklist", "checklist"),
    ("Chat", "chat"),
    ("Database", "database"),
    ("Map", "map"),
    ("Presentation", "presentation"),
];

/// On a phone the dock's bar floats over every page: what fills the page is drawn on beneath it, and
/// what is read or pressed starts clear of it.
#[test]
fn on_a_phone_every_kind_of_page_runs_on_beneath_the_bar() {
    let mut host = HostTest::start(Options::default());
    for (kind, _) in KINDS {
        add_to_my_files(&mut host, kind);
    }
    host.become_a_phone("390x600");
    for (kind, name) in KINDS {
        host.click("#dock.back");
        host.pause(600);
        if !host.shown("Button \"New in My files\"") {
            goes_into(&mut host, "My files");
        }
        let row = file_row(&mut host, kind);
        host.click(&row);
        host.wait(&format!("Pane \"{kind}\""));
        host.pause(900);
        host.run(&["settle"]);
        host.snapshot(&format!("on_a_phone_a_{name}_beneath_the_bar"));
    }
    host.close();
}
