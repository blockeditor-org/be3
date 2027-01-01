use super::*;

/// The kind is found by its name, and the file chooser is open as soon as it is pressed: once it
/// is dismissed the picker lists what it did, with what was typed still there.
#[test]
fn a_new_image_opens_the_file_chooser_at_once_and_none_chosen_leaves_the_picker_as_it_was() {
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    host.click("#picker.every");
    host.wait("SearchInput \"Find a kind\" focused");
    // The page slides in.
    host.pause(600);
    host.type_text("image");
    host.run(&["settle"]);
    let image = kind_of_block(&mut host, "Image");
    host.run(&["dismiss", &image]);
    host.run(&["settle"]);
    host.wait("SearchInput \"Find a kind\" value=\"image\"");
    assert!(host.shown(&image));
    host.key("Escape");
    host.gone("#picker.page");
    host.close();
}
