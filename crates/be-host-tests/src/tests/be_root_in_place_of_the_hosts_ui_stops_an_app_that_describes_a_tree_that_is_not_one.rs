use super::*;

/// What the host says of each update to its tree the triangle publishes when a digit key asks
/// (be-app-example-triangle's `Broken`): its key and why the update is not a tree.
pub(super) const BROKEN: [(&str, &str); 4] = [
    ("1", "node 1 lists node 2 as a child twice"),
    ("2", "node 3 is a text run without a value"),
    ("3", "node 3 is its own ancestor"),
    ("4", "it focuses node 9, which is not in its tree"),
];

/// Makes a triangle named `name` in My files, which opens it, and gives it the keyboard.
pub(super) fn open_triangle(host: &mut HostTest, name: &str) {
    start_adding_to_my_files(host, "Triangle");
    host.key("ctrl+a");
    host.type_text(name);
    host.key("Enter");
    host.wait(&format!("TreeItem \"{name}\""));
    host.click("Image \"Triangle\"");
}

/// Presses `key` on the triangle, which describes its screen in an update that is not a tree,
/// and waits for the host to stop it for it: its frame says why in place of the triangle, and a
/// toast says it stopped.
pub(super) fn break_triangle(host: &mut HostTest, key: &str, why: &str) {
    let why = format!("it described its screen in an accessibility tree that is not one: {why}");
    host.key(key);
    host.wait(&format!("Label value=\"{why}\""));
    host.gone("Image \"Triangle\"");
    host.run(&["settle"]);
    let toast = format!("Alert \"Triangle stopped: {why}\"");
    assert!(host.tree().contains(&toast), "a toast says {toast}");
}

#[test]
fn be_root_in_place_of_the_hosts_ui_stops_an_app_that_describes_a_tree_that_is_not_one() {
    // An app's update to its accessibility tree that AccessKit would reject (a child listed
    // twice, a text run without its text, a cycle, a focus outside the tree) stops that app, as a
    // panic would, rather than the host: the root refuses it where it grafts the app's tree
    // (be-sdk-app-host's `Graft::update`), its toast names the problem, and the files' app beside
    // it goes on describing itself, each triangle made after another stopped listed in it.
    let mut host = HostTest::start(Options::default());
    for (index, (key, why)) in BROKEN.iter().enumerate() {
        let name = format!("Triangle {}", index + 1);
        open_triangle(&mut host, &name);
        break_triangle(&mut host, key, why);
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.wait("Pane \"Files\"");
    host.snapshot("be_root_stops_an_app_that_describes_a_tree_that_is_not_one");
    host.close();
}
