use super::*;

const SENTENCE: &str =
    "A newer version of the app made the data on this device. Update the app to open it.";

/// A device that ran a newer build says so of its blocks and of its accounts alike, and offers
/// neither to try again nor to delete any of it: the build that reads it finds all of it.
#[test]
fn a_device_whose_data_a_newer_build_made_asks_for_an_update_and_loses_none() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Recipes");
    host.wait("TreeItem \"Recipes\"");
    for file in ["be-refs.sqlite3", "accounts.sqlite3"] {
        host.restart_over(file, "PRAGMA user_version = 99", SENTENCE);
        host.gone("ProgressIndicator");
        host.gone("Button \"Try again\"");
        host.gone("Button \"Start over on this device...\"");
        host.snapshot(&format!("a_newer_builds_{}", file.replace('.', "_")));
        host.restart_over(file, "PRAGMA user_version = 0", "TreeItem \"Recipes\"");
    }
    host.close();
}
