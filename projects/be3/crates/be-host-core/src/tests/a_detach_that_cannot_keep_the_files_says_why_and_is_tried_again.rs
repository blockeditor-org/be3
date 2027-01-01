use be_type_text::TextBlock;
use be_wasm_stack_api::Detaching;

use super::*;

/// Where this device can't keep what was fetched, as the files are given to the local account or as
/// that is listed, the page says why: Cancel opens the account as it was and leaves nothing of the
/// local one, and another try goes on.
#[test]
fn a_detach_that_cannot_keep_the_files_says_why_and_is_tried_again() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let block = Uuid::now_v7();
    harness.save_elsewhere(block, &TextBlock::of("written elsewhere"));
    let run = |file: &str, statements: &str| {
        rusqlite::Connection::open(data.join(file))
            .and_then(|file| file.execute_batch(statements))
            .expect("the statements run");
    };
    let given = || -> i64 {
        rusqlite::Connection::open(data.join("be-refs.sqlite3"))
            .and_then(|file| {
                let of_local = "SELECT COUNT(*) FROM refs WHERE server = ''";
                file.query_row(of_local, [], |row| row.get(0))
            })
            .expect("the refs are read")
    };
    let failed = |view: &CoreView| matches!(view.detaching, Some(Detaching::Failed(_)));
    let as_it_was =
        |view: &CoreView| view.company && view.settings.is_some() && view.detaching.is_none();

    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, as_it_was);
    run(
        "be-refs.sqlite3",
        "CREATE TRIGGER full BEFORE INSERT ON refs WHEN NEW.server = ''
         BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
    );
    core.ask(CoreCommand::DetachAccount);
    asks_to_detach(&mut core);
    core.ask(CoreCommand::Detach);
    opens(&mut core, failed);
    run("be-refs.sqlite3", "DROP TRIGGER full");

    run(
        "accounts.sqlite3",
        "CREATE TRIGGER full BEFORE INSERT ON saved_accounts
         BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
    );
    core.ask(CoreCommand::DetachAgain);
    // It was given the files, so what fails is this try, not the one before.
    until(&mut core, || given() > 0);
    opens(&mut core, failed);
    core.ask(CoreCommand::CancelDetach);
    opens(&mut core, as_it_was);
    assert_eq!(given(), 0, "nothing of it is left");

    core.ask(CoreCommand::DetachAccount);
    asks_to_detach(&mut core);
    core.ask(CoreCommand::Detach);
    opens(&mut core, failed);
    run("accounts.sqlite3", "DROP TRIGGER full");
    core.ask(CoreCommand::DetachAgain);
    opens(&mut core, |view| view.settings.is_some());
    core.stop();
    be_host_stack::stop_and_wait();
    let text = alone_with(&harness, &data, block);
    assert_eq!(text.as_deref(), Some("written elsewhere"));
    let _ = std::fs::remove_dir_all(&data);
}
