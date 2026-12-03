use super::*;

/// The left edges of the text surfaces the tree shows.
fn surfaces(host: &mut HostTest) -> Vec<f32> {
    host.tree()
        .lines()
        .filter(|line| line.contains("#text.surface at "))
        .filter_map(|line| {
            line.split("#text.surface at ")
                .nth(1)?
                .split(',')
                .next()?
                .parse()
                .ok()
        })
        .collect()
}

/// Two texts open side by side, as the person left them, come back so after a restart, and the
/// window's accessibility tree takes each once. be-host draws its root more than once a frame
/// (its passes), and published the root's tree each time, so the window listed the root's
/// graft twice: a duplicate child, which accesskit rejects with a panic on a platform that reads
/// the tree, and which the tree drive reads checks for too (`duplicate_child`).
#[test]
fn two_texts_side_by_side_describe_themselves_after_a_restart() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    start_adding_to_my_files(&mut host, "Text");
    host.key("ctrl+a");
    host.type_text("Second");
    host.key("Enter");
    host.wait("TreeItem \"Second\"");
    host.wait("Tab \"Second\"");
    let shown = host.place("#text.surface");
    let edge = format!(
        "{:.0},{:.0}",
        shown.0 + shown.2 * 0.95,
        shown.1 + shown.3 * 0.5
    );
    host.run(&["drag", "Tab \"Text\"", &edge]);
    host.run(&["settle"]);
    host.pause(1000);
    let beside = surfaces(&mut host);
    assert!(
        beside.len() == 2 && (beside[0] - beside[1]).abs() > 100.0,
        "the texts are side by side: {beside:?}"
    );

    host.restart();
    host.wait("Tab \"Second\"");
    host.gone("#editor.loading");
    host.run(&["settle"]);
    host.pause(1000);
    let restored = surfaces(&mut host);
    assert!(
        restored.len() == 2 && (restored[0] - restored[1]).abs() > 100.0,
        "both texts come back side by side, each described once: {restored:?}"
    );
    host.close();
}
