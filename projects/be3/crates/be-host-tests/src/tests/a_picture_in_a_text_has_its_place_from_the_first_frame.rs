use super::*;

/// A text opened again places the picture in it as large as it is in the first frame it shows
/// itself in, before the picture is drawn, and the words below it stay where they are.
#[test]
fn a_picture_in_a_text_has_its_place_from_the_first_frame() {
    let path = blue_picture();
    let mut host = HostTest::start(Options {
        // A preview's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("MultilineTextInput");
    host.type_text("above");
    host.click("#text.insert-block");
    host.wait("#picker.new.import");
    host.run(&["upload", &path, "#picker.new.import"]);
    host.gone("#picker.new.import");
    host.wait("#text.embed.0");
    host.type_text("below");
    host.synced();
    host.run(&["settle"]);
    let placed = host.place("#text.embed.0");
    host.snapshot("a_picture_in_a_text");

    host.click("Button \"Close tab\"");
    host.gone("#text.surface");
    host.run(&["step", "on"]);
    host.run(&[
        "--no-settle",
        "click",
        "#file-tree.files > TreeItem \"above\"",
    ]);
    let mut shown = 0;
    for frame in 0..40 {
        host.run(&["--no-settle", "pause", "16"]);
        if !host.tree().contains("#text.surface") {
            continue;
        }
        shown += 1;
        assert!(
            host.tree().contains("#text.embed.0"),
            "in frame {frame} the text shows no picture:\n{}",
            host.tree()
        );
        assert_eq!(host.place("#text.embed.0"), placed, "in frame {frame}");
    }
    assert!(shown > 5, "the text shows");
    host.run(&["step", "off"]);

    host.double_click("#text.embed.0");
    host.wait("Tab \"Blue.png\"");
    host.close();
    let _ = std::fs::remove_file(&path);
}
