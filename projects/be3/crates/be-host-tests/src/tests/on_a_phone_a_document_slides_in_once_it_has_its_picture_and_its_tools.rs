use super::*;

const FRAMES: usize = 24;

#[test]
fn on_a_phone_a_document_slides_in_once_it_has_its_picture_and_its_tools() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.run(&["type", "A line of the text."]);
    host.run(&["resize", "390x844"]);
    host.click("#dock.back");
    host.pause(600);
    host.gone("Pane \"Text\"");
    host.wait("TreeItem \"Text\"");
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "down", "TreeItem \"Text\""]);
    eprintln!("== down {}", host.tree().contains("Pane \"Text\""));
    host.run(&["--no-settle", "up"]);
    for frame in 0..FRAMES {
        host.record_frame();
        let tree = host.tree();
        eprintln!("== {frame} {}", tree.lines().filter(|l| l.contains("Pane") || l.contains("Undo") || l.contains("TreeItem \"Text") || l.contains("Opening") || l.contains("text.surface")).map(|l| l.trim().chars().take(70).collect::<String>()).collect::<Vec<_>>().join(" | "));
        host.run(&["--no-settle", "pause", "16"]);
    }
    host.run(&["step", "off"]);
    host.snapshot("on_a_phone_a_document_slides_in_once_it_has_its_picture_and_its_tools");
    host.close();
}
