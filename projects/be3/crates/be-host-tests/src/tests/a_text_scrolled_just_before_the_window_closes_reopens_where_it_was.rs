use super::*;

/// The first line shown at the top of the text.
pub(super) fn top_line(host: &mut HostTest) -> usize {
    let (_, top, _, _) = host.place("#text.surface");
    let tree = host.tree();
    let shown = |line: &str| -> Option<(f32, usize)> {
        let (_, name) = line.split_once("Label value=\"Line ")?;
        let (_, at) = line.split_once(" at ")?;
        let y: f32 = at
            .split([',', ' '])
            .filter(|part| !part.is_empty())
            .nth(1)?
            .parse()
            .ok()?;
        Some((y, name.split('"').next()?.parse().ok()?))
    };
    tree.lines()
        .filter_map(shown)
        .filter(|(y, _)| *y >= top)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("the text shows its lines")
        .1
}

/// Where a text stands is sent every few seconds at most: closing the window sends what waits,
/// though nothing else is unsaved.
#[test]
fn a_text_scrolled_just_before_the_window_closes_reopens_where_it_was() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    let text = (1..=200).map(|line| format!("Line {line}\n"));
    host.run(&["clipboard", &text.collect::<String>()]);
    host.key("ctrl+v");
    host.pause(6000);
    host.run(&["scroll", "#text.surface", "-500"]);
    let first = top_line(&mut host);
    host.run(&["scroll", "#text.surface", "-1000"]);
    let left = top_line(&mut host);
    assert!(
        left < first && first < 200,
        "it scrolled twice: {first}, {left}"
    );

    host.run(&["--no-settle", "close"]);
    host.start_again();
    host.click("TreeItem \"Line 1\"");
    host.wait("#text.surface");
    host.gone("#editor.loading");
    host.run(&["settle"]);
    assert_eq!(top_line(&mut host), left);
    host.close();
}
