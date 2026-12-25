use super::*;

/// What the host says of each update to its tree the triangle publishes when a digit key asks
/// (be-app-example-triangle's `Broken`): its key and why the update is not a tree.
const BROKEN: [(&str, &str); 4] = [
    ("1", "node 1 lists node 2 as a child twice"),
    ("2", "node 3 is a text run without a value"),
    ("3", "node 3 is its own ancestor"),
    ("4", "it focuses node 9, which is not in its tree"),
];

/// Presses `key` on the triangle, which describes its screen in an update that is not a tree,
/// which stops it, until it is opened no more: its place says why.
fn break_triangle(host: &mut HostTest, key: &str, why: &str) {
    let why = format!("it described its screen in an accessibility tree that is not one: {why}");
    for _ in 0..3 {
        host.click("Image \"Triangle\"");
        host.key(key);
        host.run(&["settle"]);
    }
    host.wait(&format!(
        "Label value=\"Triangle stopped 3 times showing this: {why}\""
    ));
    assert!(!host.tree().contains("Alert "), "and no toast says it too");
}

#[test]
fn stops_an_app_that_describes_a_tree_that_is_not_one() {
    // An app's update to its accessibility tree that AccessKit would reject (a child listed
    // twice, a text run without its text, a cycle, a focus outside the tree) stops that app, as a
    // panic would, rather than the host: the root refuses it where it grafts the app's tree
    // (be-sdk-app-host's `Graft::update`), its place names the problem, and the files' app beside
    // it goes on describing itself, each triangle made after another stopped listed in it.
    let mut host = HostTest::start(Options::default());
    host.expect_stops();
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
