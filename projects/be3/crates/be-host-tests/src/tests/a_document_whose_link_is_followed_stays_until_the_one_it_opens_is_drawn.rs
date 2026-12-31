use super::*;

/// The first link in a text, to a canvas that sends nothing yet (`hold`): the text, whose editor
/// joined the dock, is seen for a moment longer, while the tab has both already.
#[test]
fn a_document_whose_link_is_followed_stays_until_the_one_it_opens_is_drawn() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.click("Button \"Close tab\"");
    host.gone("Tab \"Canvas\"");
    let menu = row_menu(&mut host, "Canvas");
    host.click(&menu);
    host.click("MenuItem \"Copy\"");
    let copied = host.run(&["clipboard"]);
    let url = copied.split_whitespace().last().expect("a URL").to_owned();
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("A line of the text.");
    host.key("Enter");
    host.type_text(&format!("{url} "));
    host.synced();
    host.click("Label value=\" Canvas \"");
    host.wait("#text.embed.0.open");

    host.run(&["step", "on"]);
    host.run(&["hold", "be3.infinite-canvas"]);
    host.run(&["--no-settle", "click", "#text.embed.0.open"]);
    host.wait("Tab \"Canvas +1\"");
    host.gone("#text.surface");
    host.record_frame();
    host.run(&["--no-settle", "pause", "300"]);
    host.record_frame();
    host.run(&["hold", "off"]);
    host.run(&["step", "off"]);
    host.run(&["settle"]);
    host.snapshot("a_document_whose_link_is_followed_stays_until_the_one_it_opens_is_drawn");
    host.close();
}
