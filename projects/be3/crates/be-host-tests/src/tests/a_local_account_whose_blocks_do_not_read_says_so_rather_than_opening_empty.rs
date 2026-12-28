use super::*;

const SENTENCE: &str =
    "The data on this device was made by another version of the app or is damaged. Update the app, or start over.";

/// A local account whose blocks' rows this build does not read says so, and does not open as if it
/// had none: they are kept until the person starts over, which leaves the account.
#[test]
fn a_local_account_whose_blocks_do_not_read_says_so_rather_than_opening_empty() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Recipes");
    host.wait("TreeItem \"Recipes\"");
    host.restart_over("be-refs.sqlite3", "UPDATE refs SET value = x'07'", SENTENCE);
    host.gone("ProgressIndicator");
    host.click("Button \"Start over on this device...\"");
    host.wait("This removes the blocks of this account.");
    host.click("Button \"Delete\"");
    host.wait("Pane \"Files\"");
    host.gone("TreeItem \"Recipes\"");
    host.restart();
    host.close();
}
