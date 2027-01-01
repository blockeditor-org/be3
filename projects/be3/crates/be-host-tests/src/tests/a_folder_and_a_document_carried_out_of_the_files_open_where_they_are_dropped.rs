use super::*;

/// Drops the row `name` of the files at `to`, and waits until its tab shows.
fn drops(host: &mut HostTest, name: &str, to: (f32, f32)) -> (f32, f32, f32, f32) {
    let row = file_row(host, name);
    carry_to(host, &row, to);
    host.run(&["up"]);
    let tab = format!("Tab \"{name}\"");
    host.wait(&tab);
    glide(host);
    host.synced();
    host.place(&tab)
}

/// At the edge of a pane it opens beside that, a page of the files as a document does, and in its row
/// of tabs among those.
#[test]
fn a_folder_and_a_document_carried_out_of_the_files_open_where_they_are_dropped() {
    let mut host = HostTest::start(Options::default());
    goes_into(&mut host, "My files");
    for name in ["Plans", "Trips"] {
        makes_a_folder(&mut host, name);
    }
    for name in ["First", "Second", "Third"] {
        adds(&mut host, "My files", name);
    }
    for name in ["Second", "Third"] {
        let tab = format!("Tab \"{name}\"");
        let tree = host.tree();
        let within = tree.lines().skip_while(|line| !line.contains(&tab));
        let close = (within.flat_map(str::split_whitespace))
            .find(|word| word.starts_with("#dock.tab.") && word.ends_with(".close"));
        host.click(close.expect("the tab has a button closing it"));
        host.gone(&tab);
    }
    glide(&mut host);

    let (left, top, width, height) = host.place("Pane \"Text\"");
    let edge = (left + width - 6.0, top + height / 2.0);
    let row = file_row(&mut host, "Second");
    carry_to(&mut host, &row, edge);
    host.wait("#dock.drop");
    host.key("Escape");
    host.pause(1000);
    host.gone("#root.carried");
    host.gone("#dock.drop");
    host.run(&["up"]);
    host.synced();
    assert_eq!(host.count("Tab \"Second\""), 0, "Escape puts it down");

    carry_to(&mut host, &row, edge);
    host.pause(1000);
    let opening = host.place("#dock.drop");
    assert!(opening.0 > left + width * 0.4, "it opens at the right");
    host.snapshot("a_file_carried_to_a_panes_edge_opens_beside_it");
    host.run(&["up"]);
    host.wait("Tab \"Second\"");
    glide(&mut host);
    host.synced();
    let (first, second) = (host.place("Tab \"First\""), host.place("Tab \"Second\""));
    assert!(second.0 > left + width * 0.4, "it is where it was dropped");
    assert_eq!(second.1, first.1);
    assert_eq!(host.count("Pane \"Text\""), 2, "both show");
    host.type_text("Typed at once");
    host.wait("Typed at once");

    let along = (first.0 + first.2 + 40.0, first.1 + first.3 / 2.0);
    let third = drops(&mut host, "Third", along);
    assert_eq!(third.1, first.1);
    assert!(
        third.0 > first.0 && third.0 < second.0,
        "in the row of First"
    );
    assert_eq!(host.count("Pane \"Text\""), 2, "in place of First");

    let beneath = (left + width * 0.75, 714.0);
    let plans = drops(&mut host, "Plans", beneath);
    assert!(plans.1 > top + height * 0.4, "it is beneath Second");
    host.wait("SearchInput \"Search Plans\"");

    let along = (second.0 + second.2 + 40.0, second.1 + second.3 / 2.0);
    let trips = drops(&mut host, "Trips", along);
    assert_eq!(trips.1, second.1);
    assert!(trips.0 > second.0, "in the row of Second");
    host.wait("SearchInput \"Search Trips\"");
    host.wait("SearchInput \"Search Plans\"");
    host.snapshot("a_folder_and_a_document_carried_out_of_the_files_open_where_they_are_dropped");

    // One that is open moves there, and a tab that opened where it was dropped moves on as any other.
    let first = host.place("Tab \"First\"");
    let moved = drops(&mut host, "Third", (left + width * 0.25, 714.0));
    assert!(moved.1 > top + height * 0.4, "it is beneath First");
    assert_eq!(host.count("Tab \"Third\""), 1);
    let beside = (first.0 + first.2 - 6.0, first.1 + first.3 / 2.0);
    let beside = format!("{:.0},{:.0}", beside.0, beside.1);
    host.run(&["drag", "Tab \"Second\"", &beside]);
    glide(&mut host);
    host.synced();
    // The row has room for all its tabs.
    host.run(&["resize", "1400x720"]);
    glide(&mut host);
    let (first, second) = (host.place("Tab \"First\""), host.place("Tab \"Second\""));
    assert_eq!(second.1, first.1);
    assert!(second.0 < left + width * 0.4, "it is in the row of First");
    host.close();
}
