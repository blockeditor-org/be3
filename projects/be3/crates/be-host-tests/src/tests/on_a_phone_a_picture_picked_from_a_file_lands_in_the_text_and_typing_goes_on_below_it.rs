use super::*;

/// The text's Insert a block opens the picker as a sheet, whose Import takes a picture from a
/// file: the text shows it under the words the caret stood behind, no wider than the text, and has
/// the keyboard again.
#[test]
fn on_a_phone_a_picture_picked_from_a_file_lands_in_the_text_and_typing_goes_on_below_it() {
    let path = blue_picture();
    let mut host = HostTest::start(Options {
        // A preview's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.become_a_phone("390x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.pause(600);
    let kind = kind_of_block(&mut host, "Text");
    tap(&mut host, &kind);
    host.pause(600);
    host.wait("MultilineTextInput focused");
    tap(&mut host, "MultilineTextInput");
    host.type_text("before");
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    host.wait("#picker.new.import");
    host.run(&["back"]);
    host.pause(600);
    host.gone("#picker.new.import");
    let state = host.run(&["state"]);
    assert!(
        state.contains("its keyboard shown"),
        "picking none goes back to typing: {state}"
    );
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    host.wait("#picker.new.import");
    host.run(&["upload", &path, "#picker.new.import"]);
    // It clicks with a mouse, which would stay over the format bar: a phone has none.
    host.run(&["leave"]);
    host.pause(600);
    host.gone("#picker.new.import");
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
    let _ = std::fs::remove_file(&path);
}
