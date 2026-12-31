use super::*;

#[test]
fn on_a_phone_a_block_put_in_a_text_is_there_after_a_back_right_away() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.page");
    host.pause(600);
    host.run(&["tap", "Button \"Text\""]);
    host.pause(600);
    host.wait("MultilineTextInput focused");
    host.type_text("above\n");
    host.run(&["tap", "#text.insert-block"]);
    host.wait("ListBoxOption \"Canvas");
    host.pause(600);
    host.run(&["--no-settle", "tap", "ListBoxOption \"Canvas"]);
    host.run(&["back"]);
    host.pause(1500);
    host.gone("Pane \"Text\"");
    goes_into(&mut host, "My files");
    host.run(&["tap", "TreeItem \"above\" description=\"Text\""]);
    host.pause(600);
    host.wait("Pane \"Text\"");
    host.wait("#text.embed.0");
    host.close();
}
