use super::*;

/// The root's instances running `app`'s editors, as `drive running` lists them.
fn instances(host: &mut HostTest, app: &str) -> Vec<String> {
    let mut instances: Vec<String> = host
        .run(&["running"])
        .lines()
        .filter(|line| line.starts_with(&format!("{app} ")))
        .filter_map(|line| {
            line.rsplit_once(" in ")
                .map(|(_, instance)| instance.to_owned())
        })
        .collect();
    instances.sort_unstable();
    instances.dedup();
    instances
}

#[test]
fn be_root_runs_a_dialog_of_the_sessions_app_in_its_instance() {
    // The workspace's add picker is a dialog the workspace places that its own staged app runs:
    // under the root it opens in the instance running the workspace, as the children of one
    // staged app share one (`Pool`), rather than in another.
    let mut host = HostTest::start(Options::default());
    assert_eq!(instances(&mut host, "be3.workspace-ui").len(), 1);
    open_add_to_my_files(&mut host);
    host.wait("#picker.child");
    let running = host.run(&["running"]);
    assert!(
        running
            .lines()
            .filter(|line| line.starts_with("be3.workspace-ui "))
            .count()
            >= 2,
        "the picker is an editor of the workspace's app: {running}"
    );
    assert_eq!(
        instances(&mut host, "be3.workspace-ui").len(),
        1,
        "the picker runs in the workspace's instance: {running}"
    );
    host.key("Escape");
    host.gone("#picker.child");
    host.run(&["settle"]);
    assert_eq!(
        instances(&mut host, "be3.workspace-ui").len(),
        1,
        "closing the picker leaves the workspace's instance running"
    );
    host.close();
}
