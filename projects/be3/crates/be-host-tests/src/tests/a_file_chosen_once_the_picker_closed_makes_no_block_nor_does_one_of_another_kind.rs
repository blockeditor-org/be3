use super::*;

/// The system's chooser stays open though the picker it was asked in closes: a file chosen in it
/// then makes nothing, and the picker asks again. One the kind does not take is refused where it
/// was asked for.
#[test]
fn a_file_chosen_once_the_picker_closed_makes_no_block_nor_does_one_of_another_kind() {
    let folder = std::env::temp_dir().join(format!("be3-refused-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the files it picks");
    let file = |name: &str, bytes: &[u8]| {
        let path = folder.join(name);
        std::fs::write(&path, bytes).expect("the test writes the files it picks");
        path.to_string_lossy().into_owned()
    };
    let (red, notes) = (file("Red.png", &PNG), file("notes.txt", b"no image"));
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    let image = kind_of_block(&mut host, "Image");
    host.run(&["--no-settle", "click", &image]);
    host.run(&["--no-settle", "key", "Escape"]);
    host.gone("#picker.search");
    let new = files_button(&mut host, "new");
    host.run(&["upload", &red, &new]);
    host.wait("#picker.search");
    host.run(&["settle"]);
    assert!(!host.shown("TreeItem \"Red.png\""), "{}", host.tree());

    let image = kind_of_block(&mut host, "Image");
    host.run(&["upload", &notes, &image]);
    host.wait("notes.txt can't be read as this kind of block.");
    host.click("Button \"Dismiss\"");
    host.wait("#picker.search");
    assert!(!host.shown("TreeItem \"notes.txt\""), "{}", host.tree());
    choose_file_type(&mut host, "Image", &red);
    host.wait("TreeItem \"Red.png\"");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
