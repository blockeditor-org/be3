use super::*;

/// The tables of the device's journals and kept edits (be-block-client's `refs::Table::code`):
/// `JournalBase`, `JournalEntry`, `OpenEdits` and `OpenEdit`.
const UNSEALED: &str = "DELETE FROM refs WHERE kind IN (11, 12, 20, 39)";

/// An update may write journals another way and drop the edits no commit holds, so the window
/// closes once what was typed is sealed, long saved though it is, here with no server to send it to.
#[test]
fn closing_the_window_right_after_an_edit_seals_it() {
    const NOTES: [&str; 2] = ["First", "Second"];
    let mut host = HostTest::start(Options::default());
    host.offline();
    for note in NOTES {
        add_to_my_files(&mut host, "Text");
        host.click("#text.surface");
        host.type_text(note);
        host.wait(&format!("TreeItem \"{note}\""));
    }
    // Written by then, and not yet left alone for long enough to be sealed.
    host.pause(3000);
    host.changed_before_next_start("be-refs.sqlite3", UNSEALED);
    host.run(&["--no-settle", "close"]);
    host.start_again();
    for note in NOTES {
        host.click(&format!("TreeItem \"{note}\""));
        host.wait(&format!("Label value=\"{note}\""));
    }
    host.close();
}
