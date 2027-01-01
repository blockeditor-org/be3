use super::*;

/// The size of the button `target` and how far down the window it is, which its bar's slide from the
/// side leaves alone.
fn stands(tree: &str, target: &str) -> Option<(String, String)> {
    let line = tree.lines().find(|line| line.contains(target))?;
    let (at, size) = line.split(" at ").nth(1)?.split_once(" size ")?;
    let size = size.split(' ').next()?;
    Some((at.split(',').nth(1)?.to_owned(), size.to_owned()))
}

/// A bar over a phone's page is made of pieces. A text hears that its dock is a phone's in what its
/// host tells it, and may not draw a bar before that.
#[test]
fn on_a_phone_an_opened_texts_bar_is_in_pieces_from_its_first_picture() {
    let mut host = HostTest::start(Options::default());
    for name in ["First", "Second"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.synced();
    // It starts with the second open, so the first has yet to be shown.
    host.restart_on_a_phone("Toolbar \"Second tools\"");
    host.run(&["back"]);
    host.pause(600);
    goes_into(&mut host, "My files");
    let first = file_row(&mut host, "First");
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "click", &first]);
    let mut stood = Vec::new();
    for _ in 0..60 {
        stood.extend(stands(&host.tree(), "#text.format.bold"));
        host.run(&["--no-settle", "pause", "16"]);
    }
    host.run(&["step", "off"]);
    host.pause(600);
    host.wait("#text.format.bold");
    let last = stands(&host.tree(), "#text.format.bold").expect("the bar is there");
    assert!(stood.len() > 1, "it came while the clock was stepped");
    assert!(
        stood.iter().all(|one| *one == last),
        "{stood:?}, then {last:?}"
    );
    host.close();
}
