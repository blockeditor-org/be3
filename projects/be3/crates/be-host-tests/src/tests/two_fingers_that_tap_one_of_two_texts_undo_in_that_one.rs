use super::*;

/// Two texts side by side share one document of their app, and both have something to undo: two
/// fingers undo in the one they tap.
#[test]
fn two_fingers_that_tap_one_of_two_texts_undo_in_that_one() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
        host.wait(&format!("Tab \"{name}\""));
    }
    let shown = host.place("#text.surface");
    let edge = format!(
        "{:.0},{:.0}",
        shown.0 + shown.2 * 0.95,
        shown.1 + shown.3 * 0.5
    );
    host.run(&["drag", "Tab \"One\"", &edge]);
    host.run(&["settle"]);
    let text = |name: &str| format!("MultilineTextInput value=\"{name}\"");
    let write = |host: &mut HostTest, name: &str| {
        host.click(&format!("Tab \"{name}\""));
        host.run(&["settle"]);
        host.wait("MultilineTextInput focused");
        host.type_text(name);
        host.wait(&format!("{} focused", text(name)));
    };
    write(&mut host, "One");
    for (tapped, left) in [("Two", "One"), ("One", "Two")] {
        // Both have something to undo. The press on its tab is not the second of a double one,
        // which names it.
        host.run(&["pause", "700"]);
        write(&mut host, "Two");
        let (x, y, width, height) = host.place(&text(tapped));
        let at = |part: f32| format!("{:.0},{:.0}", x + width * part, y + height * 0.5);
        let (first, second) = (format!("0={}", at(0.4)), format!("1={}", at(0.6)));
        host.run(&["touch", "down", &first, &second]);
        host.run(&["touch", "up"]);
        host.gone(&text(tapped));
        host.run(&["settle"]);
        let tree = host.tree();
        assert!(tree.contains(&text(left)), "{left} is left alone:\n{tree}");
    }
    host.close();
}
