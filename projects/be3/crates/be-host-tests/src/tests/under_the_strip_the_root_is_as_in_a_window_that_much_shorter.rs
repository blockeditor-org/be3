use super::*;

/// What a host in a window of `size` shows of its root, each line with its place moved up by `top`.
fn shown(options: Options, size: &str, top: f32) -> Vec<String> {
    let mut host = HostTest::start(options);
    host.run(&["resize", size]);
    add_to_my_files(&mut host, "Text");
    let tree = host.tree();
    host.close();
    tree.lines()
        // The strip's own tree comes after the root's.
        .take_while(|line| !line.contains("#reports."))
        .filter(|line| !line.contains("#root ") && !line.starts_with("Window "))
        .map(|line| {
            let Some((what, place)) = line.rsplit_once(" at ") else {
                return line.to_owned();
            };
            let (x, rest) = place.split_once(',').expect("a place is x,y");
            let (y, size) = rest.split_once(' ').expect("a size follows");
            let y: f32 = y.parse().expect("y is a number");
            format!("{what} at {x},{} {size}", y - top)
        })
        .collect()
}

#[test]
fn under_the_strip_the_root_is_as_in_a_window_that_much_shorter() {
    let recording = Options {
        reports: true,
        ..Options::default()
    };
    let under = shown(recording, "900x620", 20.0);
    assert_eq!(under, shown(Options::default(), "900x600", 0.0));
    assert!(
        under.iter().any(|line| line.contains("Pane \"Text\"")),
        "{under:?}"
    );
}
