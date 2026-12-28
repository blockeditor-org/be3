use super::*;

/// Nothing an app says as it opens, or its content arriving, leaves the root asking apps for
/// frames once all of it is drawn.
#[test]
fn an_open_document_at_rest_is_asked_for_no_frame() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Checklist");
    host.run(&["settle"]);
    host.pause(5_000);
    host.run(&["frames"]);
    host.pause(10_000);
    let frames = host.run(&["frames"]);
    for app in ["be3.checklist", "be3.file-tree", "be3.workspace-ui"] {
        assert!(!frames.contains(&format!("{app}: ")), "{frames}");
    }
    host.close();
}
