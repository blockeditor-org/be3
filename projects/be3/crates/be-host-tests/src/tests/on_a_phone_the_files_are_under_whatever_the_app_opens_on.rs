use super::*;
use beui_layer_drive::Reply;

/// A phone's documents are stacked over the files, however either came to show: started on the text
/// open last, back goes to the files, which the switcher goes to too, and back from them leaves the
/// app.
#[test]
fn on_a_phone_the_files_are_under_whatever_the_app_opens_on() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.become_a_phone("390x844");
    host.wait("Pane \"Text\"");
    let leaves = |host: &mut HostTest| {
        assert!(!host.shown("#dock.back"), "the files are on nothing");
        assert!(
            matches!(host.driven().request(&["back"]), Ok(Reply::Error(_))),
            "so back from them leaves the app"
        );
    };

    host.click("#dock.switch");
    host.pause(600);
    host.click("#dock.switcher.tab.1");
    host.pause(600);
    host.wait("Pane \"Files\"");
    host.gone("Pane \"Text\"");
    leaves(&mut host);

    goes_into(&mut host, "My files");
    host.run(&["tap", "TreeItem \"Text\""]);
    host.wait("Pane \"Text\"");
    host.pause(1000);
    host.run(&["settle"]);
    host.restart_on_a_phone("#dock.stack");
    assert!(
        host.shown("#dock.back"),
        "back is there with the page, so pressed at once it does not leave the app"
    );
    host.wait("Pane \"Text\"");
    host.wait("#text.surface");
    host.run(&["settle"]);
    let state = host.run(&["state"]);
    assert!(
        state.contains("wants the keyboard no"),
        "the text's dock joined with nobody having tapped it: {state}"
    );
    host.run(&["back"]);
    host.pause(600);
    host.gone("Pane \"Text\"");
    host.wait("TreeItem \"Text\"");
    host.run(&["back"]);
    host.pause(600);
    leaves(&mut host);
    host.close();
}
