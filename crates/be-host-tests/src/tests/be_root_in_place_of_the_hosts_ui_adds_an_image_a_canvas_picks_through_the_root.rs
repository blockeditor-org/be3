use super::*;

/// A canvas's Add an image asks its host for a file (`pick-file`), which the root asks of its
/// host through the stack that serves the canvas (`be3:stack`'s `services`), and the image picked
/// lands on the canvas as a card of its own.
#[test]
fn be_root_in_place_of_the_hosts_ui_adds_an_image_a_canvas_picks_through_the_root() {
    let folder = std::env::temp_dir().join(format!("be3-picked-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it picks");
    let file = folder.join("Red.png");
    std::fs::write(&file, PNG).expect("the test writes the image it picks");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options {
        // The picked image shows as a preview, a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.click("#infinite-canvas.canvas");
    let before = cards(&mut host).len();
    // The canvas's Add an image (9) opens the host's file dialog, which drive answers.
    host.key("9");
    host.run(&["upload", &path]);
    host.run(&["settle"]);
    assert_eq!(
        cards(&mut host).len(),
        before + 1,
        "the image picked lands on the canvas as a card of its own"
    );
    host.snapshot("be_root_adds_an_image_a_canvas_picks_through_the_root");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
