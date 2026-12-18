use be_sdk_root_testing::{PICKED, SAVED, SAVED_TEXT};

use super::*;

/// What a file of the test's holds, which drive's `upload` picks.
const PICKED_TEXT: &str = "twelve bytes";

/// The tree once the test root's file dialogs were answered through drive, and what its save
/// wrote.
fn answered(run: Run) -> (String, String) {
    let mut running = in_host(ROOT, run);
    let picked = running.seams.directory().join("picked.txt");
    std::fs::write(&picked, PICKED_TEXT).expect("the file to pick is written");
    let saved = running.seams.directory().join("saved.txt");
    let host = &mut running.host;
    host.drive(&["settle"]);
    // F10: the root asks its host to pick a file for the triangle, which drive answers.
    host.drive(&["key", "F10"]);
    host.drive(&["upload", picked.to_str().expect("a path in UTF-8")]);
    host.drive(&["wait", &format!("{PICKED}picked.txt:{}", PICKED_TEXT.len())]);
    // F12: the root asks where to save a file, which drive answers with `saved`.
    host.drive(&["key", "F12"]);
    host.drive(&["save", saved.to_str().expect("a path in UTF-8")]);
    host.drive(&["wait", &format!("{SAVED}saved")]);
    let tree = host.drive(&["tree"]);
    let wrote = std::fs::read_to_string(&saved).expect("the save wrote the file");
    (tree, wrote)
}

/// be-host's root path in process opens the file dialogs a root asks for an app it runs
/// (`host.pick-file`, `host.save-file`) as its own editors' are opened, on beui's headless
/// platform, where drive answers them (`upload`, `save`): the root hears the file picked and
/// writes the file saved, the same whether the rounds run their steps one at a time or all at
/// once.
#[test]
fn be_hosts_root_path_answers_the_roots_file_dialogs_through_drive_alike_one_at_a_time_and_in_parallel()
 {
    let expected = answered(Run::OneAtATime);
    assert_eq!(expected.1, SAVED_TEXT, "the save wrote what the root saved");
    assert_eq!(answered(Run::Parallel), expected, "in parallel, the same");
}
