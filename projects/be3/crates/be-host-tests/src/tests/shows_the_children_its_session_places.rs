use super::*;

#[test]
fn shows_the_children_its_session_places() {
    // The workspace the root shows places the Files in its side panel as a child: the root
    // shows the block's editor there, in the app running its staged app, which the host serves,
    // and the host tells the workspace it is available, so the files list shows in place of
    // its loading bar.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    // Its menu's Settings has the workspace place the settings, which the root shows beside them.
    open_settings(&mut host);
    host.run(&["settle"]);
    host.snapshot("be_root_shows_the_children_its_session_places");
    host.close();
}
