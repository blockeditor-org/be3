use super::*;

/// What of the canvas, its image's editor and the block stack did anything in some seconds of
/// nothing: `drive frames` lists no other.
fn at_rest(host: &mut HostTest) -> Vec<String> {
    host.run(&["settle"]);
    host.pause(2_000);
    host.run(&["frames"]);
    host.pause(5_000);
    let frames = host.run(&["frames"]);
    let drew = frames
        .lines()
        .filter(|line| line.starts_with("be3.") && !line.contains(": 0 frames"));
    drew.map(str::to_owned).collect()
}

/// A picture on a canvas just dropped, large and so drawn by an editor that stays open, and small,
/// shown from its thumbnail: nothing changes, so nothing is drawn.
#[test]
fn a_picture_on_a_canvas_at_rest_has_nothing_drawn() {
    let folder = std::env::temp_dir().join(format!("be3-at-rest-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it drops");
    let file = folder.join("Checks.bmp");
    std::fs::write(&file, checks()).expect("the test writes the image it drops");
    let mut host = HostTest::start(Options {
        // A preview is a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.run(&["grab", &file.to_string_lossy()]);
    host.run(&["drop", "#infinite-canvas.canvas"]);
    host.wait("GenericContainer #infinite-canvas.entity.");
    assert_eq!(at_rest(&mut host), [""; 0], "large");
    assert!(
        host.run(&["running"]).contains("image"),
        "its editor is open"
    );
    host.run(&["keydown", "ctrl"]);
    host.run(&["wheel", "#infinite-canvas.canvas", "8"]);
    host.run(&["keyup", "ctrl"]);
    assert_eq!(at_rest(&mut host), [""; 0], "small");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
