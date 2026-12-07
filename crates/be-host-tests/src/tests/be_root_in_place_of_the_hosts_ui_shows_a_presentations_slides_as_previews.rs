use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_shows_a_presentations_slides_as_previews() {
    // The test makes a presentation with a title page; the presentation's filmstrip places the
    // slide as a preview, which the root shows as the slide canvas's preview view in its place, and
    // the Files and the tab name the presentation by its type, from the host's catalog the root
    // tells its apps.
    let mut host = HostTest::start(Options {
        // Its slides are previews, which are textures.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Presentation");
    host.click("#presentation.add");
    host.wait("#picker.slides");
    host.click("MenuItem \"Title page\"");
    host.gone("#picker.slides");
    host.wait("#infinite-canvas.dock");
    host.run(&["settle"]);
    host.run(&["settle"]);
    host.snapshot("be_root_shows_a_presentations_slides_as_previews");
    host.close();
}
