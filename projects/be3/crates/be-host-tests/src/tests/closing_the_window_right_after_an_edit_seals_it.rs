use super::*;

/// The tables of the device's journals and kept edits (be-block-client's `refs::Table::code`):
/// `JournalBase`, `JournalEntry`, `OpenEdits` and `OpenEdit`.
const UNSEALED: &str = "DELETE FROM refs WHERE kind IN (11, 12, 20, 39)";

/// An update may write journals another way and drop the edits no commit holds, so the window
/// closes once what was typed is sealed, here with no server to send it to.
#[test]
fn closing_the_window_right_after_an_edit_seals_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.synced();
    host.click("#text.surface");
    host.offline();
    host.type_and_close("Kept");
    host.changed_before_next_start("be-refs.sqlite3", UNSEALED);
    host.start_again();
    host.click("TreeItem \"Kept\"");
    host.wait("Label value=\"Kept\"");
    host.close();
}
