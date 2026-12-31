use super::*;

/// The canvas of a slide on the stage has a dock, joined to the deck's.
#[test]
fn a_slide_picked_is_the_one_on_the_stage() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Presentation");
    for (page, shown) in [
        ("Title page", "Slide 1 of 1"),
        ("Regular page", "Slide 2 of 2"),
    ] {
        host.click("#presentation.add");
        choose_type(&mut host, page);
        host.wait(shown);
    }
    host.wait("Label value=\"Header\"");
    host.close();
}
