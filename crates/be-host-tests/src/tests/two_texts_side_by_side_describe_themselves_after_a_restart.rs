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

/// Waits for the tree to show two text surfaces side by side, a frame's worth of the stopped
/// clock at a time (the drop or the restored dock lays them out over a few frames), and says
/// where they are.
fn side_by_side(host: &mut HostTest, what: &str) -> Vec<f32> {
    host.run(&["settle"]);
    for _ in 0..120 {
        let shown = surfaces(host);
        if shown.len() == 2 && (shown[0] - shown[1]).abs() > 100.0 {
            return shown;
        }
        host.pause(16);
    }
    panic!("{what}: {:?}", surfaces(host));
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
    side_by_side(&mut host, "the texts are side by side");

    host.restart();
    host.wait("Tab \"Second\"");
    host.gone("#editor.loading");
    side_by_side(
        &mut host,
        "both texts come back side by side, each described once",
    );
    host.close();
}
