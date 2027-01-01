use be_host_stack::accounts::Detached;
use be_type_text::TextBlock;
use be_wasm_stack_api::{CoreWait, Detaching};

use super::*;

/// Begun as its server went, a detach says so and goes on by itself once it is back, in the next
/// run as well; one that ended after the local account was kept has the other let go of in the next.
#[test]
fn a_detach_goes_on_as_the_server_and_the_app_come_back() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let mut harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let block = Uuid::now_v7();
    harness.save_elsewhere(block, &TextBlock::of("written elsewhere"));
    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, |view| view.company && view.settings.is_some());
    core.ask(CoreCommand::DetachAccount);
    asks_to_detach(&mut core);

    harness.stop_server();
    core.ask(CoreCommand::Detach);
    let offline = |view: &CoreView| {
        assert_eq!(view.settings, None, "nothing of it shows");
        view.waits_for == Some(CoreWait::Detach) && view.detaching == Some(Detaching::Offline)
    };
    opens(&mut core, offline);
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, offline);
    harness.start_server();
    opens(&mut core, |view| view.settings.is_some());
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let text = alone_with(&harness, &data, block);
    assert_eq!(text.as_deref(), Some("written elsewhere"));

    let store = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    let made = store.accounts().expect("they are read").remove(0);
    let identity = store.identity(&made).expect("its keys are read");
    drop(store);
    let from = online_beside(&harness, &data);
    let store = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    store.set_active_account(&from).expect("it is open");
    let kept = Detached {
        from: (from.server.key().to_owned(), from.id),
        local: made.id,
        identity: identity.expect("they are kept"),
    };
    store.set_detaching(Some(&kept)).expect("it is kept");
    drop(store);
    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, |view| view.settings.is_some());
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let text = alone_with(&harness, &data, block);
    assert_eq!(text.as_deref(), Some("written elsewhere"));
    let _ = std::fs::remove_dir_all(&data);
}
