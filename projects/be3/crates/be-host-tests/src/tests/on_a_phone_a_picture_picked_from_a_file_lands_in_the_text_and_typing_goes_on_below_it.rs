use super::*;

/// The text's Insert a block opens the picker as a sheet, whose Import takes a picture from a
/// file: the text shows it under the words the caret stood behind, and has the keyboard again.
#[test]
fn on_a_phone_a_picture_picked_from_a_file_lands_in_the_text_and_typing_goes_on_below_it() {
    let folder = std::env::temp_dir().join(format!("be3-embedded-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it picks");
    let file = folder.join("Red.png");
    std::fs::write(&file, PNG).expect("the test writes the image it picks");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options::default());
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
    host.run(&["upload", &path, "#picker.import"]);
    host.pause(600);
    host.gone("#picker.import");
    assert!(host.tree().contains(")\\n\" focused"), "{}", host.tree());
    host.wait("#text.embed.0.edit");
    let state = host.run(&["state"]);
    assert!(state.contains("its keyboard shown"), "{state}");
    host.type_text("after");
    let tree = host.tree();
    assert!(tree.contains("before\\n![Image]("), "{tree}");
    assert!(tree.contains(")\\nafter\""), "{tree}");
    host.run(&["settle"]);
    host.snapshot("be_root_on_a_phone_a_picture_picked_from_a_file_lands_in_the_text");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
