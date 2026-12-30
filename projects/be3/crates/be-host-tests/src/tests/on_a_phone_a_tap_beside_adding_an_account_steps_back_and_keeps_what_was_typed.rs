use super::*;

/// A tap beside the sheet that asks where an account is goes a step back in it, as back does,
/// rather than closing it with what was typed.
#[test]
fn on_a_phone_a_tap_beside_adding_an_account_steps_back_and_keeps_what_was_typed() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    files_does(&mut host, "host-menu");
    host.click("#host.menu.accounts");
    host.click("Button \"Add account\"");
    host.click("#account.custom");
    host.click("#account.server");
    host.type_text("https://be.example");
    host.run(&["tap", "195,12"]);
    host.wait("#account.local");
    host.gone("#account.server");
    host.click("#account.custom");
    host.wait("#account.server");
    assert!(host.tree().contains("https://be.example"));
    host.close();
}
