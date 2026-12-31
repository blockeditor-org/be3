use super::*;

#[test]
fn a_workspace_gone_into_in_the_picker_is_where_it_adds() {
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    files_does(&mut host, "new-workspace");
    host.wait("TextInput \"Name\" value=\"New workspace\" focused");
    host.type_text("Team");
    host.key("Enter");
    host.wait("TreeItem \"Team\"");

    open_add_to_my_files(&mut host);
    host.wait("Heading \"New in My files\"");
    host.click("#picker.out");
    host.pause(600);
    host.click("ListBoxOption \"Team\"");
    host.wait("Heading \"New in Team\"");
    host.pause(600);
    choose_type(&mut host, "Text");
    host.wait("Pane \"Text\"");
    host.wait("TreeItem \"Team\" description=\"1 item\"");
    let team = file_row(&mut host, "Team");
    let text = file_row(&mut host, "Text");
    let (team, text) = (host.place(&team), host.place(&text));
    assert!(
        text.1 > team.1,
        "it is made in Team: {text:?} below {team:?}"
    );
    host.close();
}
