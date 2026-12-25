use super::*;

#[test]
fn files_dropped_on_a_program_are_the_programs() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.open_test_window("Test window");
    host.wait("Button \"Be tool wayland window — Test window\"");
    host.run(&["settle"]);
    // The test program takes files on F.
    host.key("f");
    host.run(&["settle"]);
    let place = host.place("#workspace.window");
    let at = format!("{},{}", place.0 + 40.0, place.1 + 40.0);
    let beside = format!("{},{}", place.0 + 40.0, place.1 + place.3 + 60.0);

    // A folder too, which no app takes.
    let folder = std::env::temp_dir().join(format!("be3-dropped-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder to drop");
    let file = folder.join("note.txt");
    std::fs::write(&file, "dropped").expect("a file to drop");
    let files = [&file, &folder].map(|path| path.to_str().expect("a path of text").to_owned());
    host.run(&["move", &beside]);
    host.run(&["grab", &files[0], &files[1]]);
    host.run(&["move", &at]);
    host.wait("Button \"Over — Test window\"");
    host.run(&["move", &beside]);
    host.wait("Button \"Out — Test window\"");
    host.run(&["move", &at]);
    host.wait("Button \"Over — Test window\"");
    host.run(&["ungrab"]);
    host.wait("Button \"Out — Test window\"");
    host.run(&["grab", &files[0], &files[1]]);
    host.wait("Button \"Over — Test window\"");
    host.run(&["drop"]);
    host.wait("Button \"Dropped — Test window\"");
    host.close();
}
