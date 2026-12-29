use super::*;

#[test]
fn a_presentation_menu_offers_new_slides_first() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Presentation");
    host.click("#presentation.add");
    assert!(
        !host.shown("ListBoxOption \"Text\""),
        "the other kinds wait behind More kinds"
    );
    host.snapshot("a_presentation_menu_offers_new_slides_first");
    choose_type(&mut host, "Title page");
    host.wait("Slide 1 of 1");
    host.close();
}
