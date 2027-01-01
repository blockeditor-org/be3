use be_wasm_stack_api::CoreWait;

use super::*;

/// A device that stops as an attach begins is left with a local account like any other, or with one
/// being attached: never with one that is open and being attached, which would open and be hidden
/// at once.
#[test]
fn an_account_is_closed_before_it_is_kept_as_being_attached() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let _harness = be_host_testing::Harness::start();
    let (_, data) = local();
    let mut core = started(&data, "Desk".to_owned());
    settings_of(&mut core);
    let kept = rusqlite::Connection::open(data.join("accounts.sqlite3")).expect("they open");
    kept.execute_batch(
        "CREATE TRIGGER closed_first BEFORE INSERT ON account_settings
         WHEN NEW.key = 'attaching'
             AND EXISTS (SELECT 1 FROM account_settings WHERE key = 'active_account')
         BEGIN SELECT RAISE(ABORT, 'the account is open'); END;",
    )
    .expect("the order is looked at");

    core.ask(CoreCommand::AttachAccount);
    let view = opens(&mut core, |view| {
        view.waits_for == Some(CoreWait::Account) || !be_host_base::notices::shown().is_empty()
    });
    assert!(view.attaching.is_some(), "it was kept as attached first");
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
