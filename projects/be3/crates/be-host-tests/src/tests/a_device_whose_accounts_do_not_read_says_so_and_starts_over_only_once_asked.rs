use super::*;

const SENTENCE: &str =
    "The data on this device was made by another version of the app or is damaged. Update the app, or start over.";

/// A device whose accounts hold a value this build does not read, as another build left it, says
/// so in place of a loader that never ends, on a desktop's window and a phone's, and deletes
/// nothing until the person says so: then it starts as a new device does.
#[test]
fn a_device_whose_accounts_do_not_read_says_so_and_starts_over_only_once_asked() {
    let mut host = HostTest::start(Options::default());
    host.restart_over(
        "accounts.sqlite3",
        "UPDATE account_settings SET value = x'07' WHERE key = 'active_account'",
        SENTENCE,
    );
    host.gone("ProgressIndicator");
    host.snapshot("a_device_whose_accounts_do_not_read");
    host.restart_on_a_phone(SENTENCE);
    host.snapshot("a_device_whose_accounts_do_not_read_on_a_phone");
    host.click("Button \"Start over on this device...\"");
    host.wait("Delete this device's data?");
    host.click("Button \"Cancel\"");
    host.gone("Delete this device's data?");
    host.click("Button \"Try again\"");
    host.wait(SENTENCE);
    host.click("Button \"Start over on this device...\"");
    host.click("Button \"Delete\"");
    host.gone(SENTENCE);
    host.wait("Pane \"Files\"");
    host.close();
}
