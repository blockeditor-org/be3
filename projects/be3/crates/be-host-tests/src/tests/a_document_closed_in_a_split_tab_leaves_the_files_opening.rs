use super::*;

/// Closed by a middle click, so that the root takes its tab away before the workspace hears.
#[test]
fn a_document_closed_in_a_split_tab_leaves_the_files_opening() {
    let mut host = HostTest::start(Options::default());
    for name in ["First", "Second"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("Tab \"{name}\" selected"));
    }
    let middle = |place: (f32, f32, f32, f32)| (place.0 + place.2 / 2.0, place.1 + place.3 / 2.0);
    let first = middle(host.place("Tab \"First\""));
    host.run(&[
        "drag",
        "Tab \"Second\"",
        &format!("{},{}", first.0, first.1),
        "14",
    ]);
    host.wait("Tab \"Second +1\" selected");

    let (left, top, width, height) = host.place("#root.dock");
    let below = (left + width * 0.6, top + height - 40.0);
    host.run(&[
        "drag",
        "Tab \"Second\"",
        &format!("{},{}", below.0, below.1),
        "14",
    ]);
    let one = host.place("Tab \"First\"");
    let other = host.place("Tab \"Second\"");
    assert!(
        other.1 > one.1 + 200.0 && other.0 == one.0,
        "the two are one over the other in one tab: {one:?} and {other:?}"
    );

    host.run(&["click", "Tab \"Second\"", "middle"]);
    host.gone("Tab \"Second");
    host.wait("Tab \"First\" selected");
    host.click("TreeItem \"Second\"");
    host.wait("Tab \"Second\" selected");
    assert!(host.shown("Tab \"First\""));
    assert_eq!(host.count("Tab \""), 3, "the files and the two texts");
    host.close();
}
