use super::*;

/// The instances of the root's running the checklist's editors, one entry an editor, as
/// `drive running` lists them.
fn checklists(host: &mut HostTest) -> Vec<String> {
    host.run(&["running"])
        .lines()
        .filter(|line| line.starts_with("be3.checklist "))
        .filter_map(|line| {
            line.rsplit_once(" in ")
                .map(|(_, instance)| instance.to_owned())
        })
        .collect()
}

#[test]
fn be_root_keeps_an_apps_instance_while_any_of_its_places_shows_it() {
    // Two checklists in tabs of their own: each runs an editor in the one instance of the
    // checklist's app the root's pool holds. Closing one tab closes its editor and leaves the other
    // running there; closing the last closes it, and the app with it.
    let mut host = HostTest::start(Options::default());
    let close = "Button \"Close tab\"";
    let added = |host: &mut HostTest| {
        add_to_my_files(host, "Checklist");
        host.wait("#checklist.add");
        host.run(&["settle"]);
    };
    added(&mut host);
    added(&mut host);
    let both = checklists(&mut host);
    assert_eq!(both.len(), 2, "each place runs an editor: {both:?}");
    assert_eq!(both[0], both[1], "in the one instance of the app: {both:?}");

    let tabs = |host: &mut HostTest| {
        let tree = host.tree();
        let ids = tree.lines().filter(|line| line.contains(close));
        let id = |line: &str| {
            line.split_whitespace()
                .find(|word| word.starts_with('#'))
                .map(str::to_owned)
        };
        ids.filter_map(id).collect::<Vec<_>>()
    };
    let open = tabs(&mut host);
    assert_eq!(open.len(), 2, "{open:?}");
    host.click(&open[0]);
    host.run(&["settle"]);
    assert_eq!(
        checklists(&mut host),
        vec![both[0].clone()],
        "the place left keeps its editor, in the instance it ran in"
    );
    host.click(&open[1]);
    host.run(&["settle"]);
    assert!(
        checklists(&mut host).is_empty(),
        "with no place left, the editor closes, and the app with it"
    );
    host.close();
}
