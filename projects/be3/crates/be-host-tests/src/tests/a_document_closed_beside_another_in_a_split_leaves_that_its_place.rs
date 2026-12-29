use super::*;

/// One document over two that are beside one another, in one tab. Closing one of the two leaves
/// the other where both were, also in the layout that the workspace keeps.
#[test]
fn a_document_closed_beside_another_in_a_split_leaves_that_its_place() {
    let mut host = HostTest::start(Options::default());
    for name in ["First", "Second", "Third"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("Tab \"{name}\" selected"));
    }
    let middle = |place: (f32, f32, f32, f32)| (place.0 + place.2 / 2.0, place.1 + place.3 / 2.0);
    let drag = |host: &mut HostTest, name: &str, (x, y): (f32, f32)| {
        host.run(&[
            "drag",
            &format!("Tab \"{name}\""),
            &format!("{x},{y}"),
            "14",
        ]);
    };
    let (left, top, width, height) = host.place("#root.dock");
    let onto = middle(host.place("Tab \"First\""));
    drag(&mut host, "Second", onto);
    host.wait("Tab \"Second +1\" selected");
    let below = top + height - 40.0;
    drag(&mut host, "Second", (left + width * 0.6, below));
    let onto = middle(host.place("Tab \"Second +1\""));
    drag(&mut host, "Third", onto);
    host.wait("Tab \"Third +2\" selected");
    drag(&mut host, "Third", (left + width - 40.0, below - 40.0));
    host.pause(600);
    let [first, second, third] =
        ["First", "Second", "Third"].map(|name| host.place(&format!("Tab \"{name}\"")));
    assert!(
        second.1 > first.1 + 200.0 && third.1 == second.1 && third.0 > second.0 + 200.0,
        "one is over the two others: {first:?}, {second:?} and {third:?}"
    );

    host.run(&["click", "Tab \"Second\"", "middle"]);
    host.gone("Tab \"Second\"");
    host.wait("Tab \"Third +1\" selected");
    host.pause(600);
    let left_alone = host.place("Tab \"Third\"");
    assert_eq!((left_alone.0, left_alone.1), (second.0, second.1));

    host.click("TreeItem \"Second\"");
    host.wait("Tab \"Second\" selected");
    host.click("Tab \"Third +1\"");
    host.wait("Tab \"First\" selected");
    let after = host.place("Tab \"Third\"");
    assert_eq!((after.0, after.1), (second.0, second.1));
    host.close();
}
