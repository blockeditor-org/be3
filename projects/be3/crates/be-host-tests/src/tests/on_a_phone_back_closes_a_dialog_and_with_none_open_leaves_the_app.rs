use super::*;
use beui_layer_drive::Reply;

/// The root says whether something of it goes back, which is what a phone asks before it hands
/// the app its back: with a dialog of the root's open back closes it, and leaves the app else.
#[test]
fn on_a_phone_back_closes_a_dialog_and_with_none_open_leaves_the_app() {
    let server = server();
    let mut host = HostTest::device(&server.account("Dev"));
    host.become_a_phone("390x844");
    host.wait("Pane \"Files\"");
    assert!(
        matches!(host.driven().request(&["back"]), Ok(Reply::Error(_))),
        "nothing goes back from the files, so a phone's back leaves the app"
    );
    files_does(&mut host, "host-menu");
    host.click("#host.menu.agents");
    host.wait("Dialog \"Agents\"");
    host.run(&["back"]);
    host.pause(600);
    host.gone("Dialog \"Agents\"");
    host.close();
}
