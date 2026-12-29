use super::*;

/// The text's bar is drawn by its app, the other by the root. A painting has the plain fill of each
/// pane that the host draws under them, and what is written on them is to be there over it.
#[test]
fn on_a_phone_glass_lies_under_the_docks_bar_and_a_texts() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    turn_glass_on(&mut host);
    host.click("Tab \"Text\"");
    host.run(&["leave"]);
    host.become_a_phone("390x844");
    host.wait("Pane \"Text\"");
    host.pause(600);
    host.wait("#text.format.bold");
    host.snapshot("on_a_phone_glass_lies_under_the_docks_bar_and_a_texts");
    host.close();
}
