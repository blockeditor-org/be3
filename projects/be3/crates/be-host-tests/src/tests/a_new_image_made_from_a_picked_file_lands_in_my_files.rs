use super::*;

/// The picker asks for the image's file: the root stores it as a file dropped on an editor would
/// be, and the image made of it reuses that part, resealed for the new block, and lands in My
/// files named after the file.
#[test]
fn a_new_image_made_from_a_picked_file_lands_in_my_files() {
    let folder = std::env::temp_dir().join(format!("be3-created-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it picks");
    let file = folder.join("Red.png");
    std::fs::write(&file, PNG).expect("the test writes the image it picks");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    choose_file_type(&mut host, "Image", &path);
    host.wait("TreeItem \"Red.png\"");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
