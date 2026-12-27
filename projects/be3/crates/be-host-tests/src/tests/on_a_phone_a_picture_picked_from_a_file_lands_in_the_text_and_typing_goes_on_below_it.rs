use super::*;

/// A blue PNG of 600 × 450 pixels: wider than the phone.
const BLUE: [u8; 128] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x02, 0x58, 0x00, 0x00, 0x01, 0xc2, 0x01, 0x03, 0x00, 0x00, 0x00, 0x09, 0xbd, 0x25,
    0x27, 0x00, 0x00, 0x00, 0x03, 0x50, 0x4c, 0x54, 0x45, 0x28, 0x78, 0xdc, 0xf9, 0xa7, 0x47, 0x83,
    0x00, 0x00, 0x00, 0x38, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0xed, 0xc1, 0x31, 0x01, 0x00, 0x00,
    0x00, 0xc2, 0xa0, 0xf5, 0x4f, 0x6d, 0x0d, 0x0f, 0xa0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xbe, 0x0c, 0x85, 0x98, 0x00, 0x01,
    0x4f, 0xc3, 0x70, 0x8f, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The text's Insert a block opens the picker as a sheet, whose Import takes a picture from a
/// file: the text shows it under the words the caret stood behind, no wider than the text, and has
/// the keyboard again.
#[test]
fn on_a_phone_a_picture_picked_from_a_file_lands_in_the_text_and_typing_goes_on_below_it() {
    let folder = std::env::temp_dir().join(format!("be3-embedded-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it picks");
    let file = folder.join("Blue.png");
    std::fs::write(&file, BLUE).expect("the test writes the image it picks");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options {
        // A preview's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.run(&["resize", "390x844"]);
    open_add_to_my_files(&mut host);
    host.wait("#picker.more");
    host.pause(600);
    tap(&mut host, "MenuItem \"Text\"");
    host.pause(600);
    host.wait("MultilineTextInput focused");
    tap(&mut host, "MultilineTextInput");
    host.type_text("before");
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    host.wait("#picker.import");
    host.run(&["back"]);
    host.pause(600);
    host.gone("#picker.import");
    let state = host.run(&["state"]);
    assert!(
        state.contains("its keyboard shown"),
        "picking none goes back to typing: {state}"
    );
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    host.wait("#picker.import");
    host.run(&["upload", &path, "#picker.import"]);
    // It clicks with a mouse, which would stay over the format bar: a phone has none.
    host.run(&["leave"]);
    host.pause(600);
    host.gone("#picker.import");
    assert!(host.tree().contains(")\\n\" focused"), "{}", host.tree());
    host.wait("#text.embed.0.edit");
    let state = host.run(&["state"]);
    assert!(state.contains("its keyboard shown"), "{state}");
    host.type_text("after");
    let tree = host.tree();
    assert!(tree.contains("before\\n![Blue.png]("), "{tree}");
    assert!(tree.contains(")\\nafter\""), "{tree}");
    host.run(&["settle"]);
    host.snapshot("be_root_on_a_phone_a_picture_picked_from_a_file_lands_in_the_text");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
