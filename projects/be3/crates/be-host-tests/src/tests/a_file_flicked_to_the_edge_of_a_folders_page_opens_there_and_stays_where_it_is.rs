use super::*;

/// The page would take what is dropped on it, and does wherever it is dropped further in.
#[test]
fn a_file_flicked_to_the_edge_of_a_folders_page_opens_there_and_stays_where_it_is() {
    let mut host = HostTest::start(Options::default());
    goes_into(&mut host, "My files");
    for name in ["Plans", "Notes"] {
        makes_a_folder(&mut host, name);
    }
    let row = file_row(&mut host, "Plans");
    let tab = host.place("Tab \"My files\"");
    let along = (tab.0 + tab.2 + 40.0, tab.1 + tab.3 / 2.0);
    carry_to(&mut host, &row, along);
    host.run(&["up"]);
    host.wait("Tab \"Plans\"");
    glide(&mut host);
    host.synced();

    let edge = "1094,374";
    let row = file_row(&mut host, "Notes");
    let from = host.place(&row);
    let at = |y: f32| format!("{},{}", from.0 + from.2 / 2.0, from.1 + from.3 / 2.0 + y);
    // Held still there since the one move that lifted it, it shows its place once that is known.
    host.run(&["down", &at(0.0)]);
    host.run(&["move", edge]);
    host.wait("#dock.drop");
    host.key("Escape");
    host.gone("#dock.drop");
    host.run(&["up"]);
    host.synced();
    assert_eq!(host.count("Tab \"Notes\""), 0);

    host.run(&["down", &at(0.0)]);
    host.run(&["move", &at(12.0)]);
    host.run(&["move", edge]);
    host.run(&["up"]);
    host.wait("Tab \"Notes\"");
    glide(&mut host);
    host.synced();
    let notes = host.place("Tab \"Notes\"");
    assert!(notes.0 > 600.0, "it opens beside Plans");
    host.wait("SearchInput \"Search Plans\"");
    file_row(&mut host, "Notes");
    host.close();
}
