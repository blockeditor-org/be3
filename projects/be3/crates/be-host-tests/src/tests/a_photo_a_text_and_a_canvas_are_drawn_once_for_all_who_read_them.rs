use super::*;

/// A tile whose render was given nothing of another block shows the picture kept for all its
/// readers, so a device that never drew it draws none (projects/be3/guides/blocks/host.md,
/// "Thumbnails"): the common kinds ask for nothing else in their previews.
#[test]
fn a_photo_a_text_and_a_canvas_are_drawn_once_for_all_who_read_them() {
    let folder = std::env::temp_dir().join(format!("be3-drawn-once-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it picks");
    let file = folder.join("Red.png");
    std::fs::write(&file, PNG).expect("the test writes the image it picks");
    let server = server();
    let mut host = HostTest::drawn_device(&server.account("Dev"));
    open_add_to_my_files(&mut host);
    choose_file_type(&mut host, "Image", &file.to_string_lossy());
    host.wait("TreeItem \"Red.png\"");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Hello there");
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    let stage = host.place("#infinite-canvas.canvas");
    let at =
        |(x, y): (f32, f32)| format!("{:.0},{:.0}", stage.0 + stage.2 * x, stage.1 + stage.3 * y);
    host.click("#infinite-canvas.dock.tool.Rectangle");
    host.run(&["drag", &at((0.2, 0.2)), &at((0.4, 0.5))]);
    for tab in 2..5 {
        host.click(&format!("#dock.tab.{tab}.close"));
        host.run(&["settle"]);
    }
    host.gone("#infinite-canvas.canvas");
    let tiles = |host: &mut HostTest| {
        host.click("TreeItem \"My files\"");
        files_arranged(host, "display.large-icons");
        host.run(&["settle"]);
        host.run(&["settle"]);
        asked_of_host(host, "keep_picture")
    };
    let drawn = tiles(&mut host);
    assert_ne!(drawn, 0, "the device that made them draws them");
    host.synced();

    let mut other = host.another_device();
    other.wait("TreeItem \"Canvas\"");
    other.synced();
    // The count is of every host of the test's process.
    assert_eq!(
        tiles(&mut other),
        drawn,
        "it shows those kept for every reader"
    );
    other.snapshot("a_device_shows_the_pictures_another_drew");
    other.close();
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
