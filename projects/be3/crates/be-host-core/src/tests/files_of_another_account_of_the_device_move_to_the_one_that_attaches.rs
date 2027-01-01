use be_type_text::TextBlock;
use be_wasm_stack_api::Arrives;

use super::*;

/// An account was detached, and its files are to go to a second one of its server: they are the
/// first one's there. That one, signed in on this device too, gives them to the second, over a
/// restart in between, and has them no more. Then they are added to as any the second has.
#[test]
fn files_of_another_account_of_the_device_move_to_the_one_that_attaches() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let block = Uuid::now_v7();
    harness.save_elsewhere(block, &TextBlock::of("written elsewhere"));
    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, |view| view.settings.is_some());
    core.ask(CoreCommand::DetachAccount);
    asks_to_detach(&mut core);
    core.ask(CoreCommand::Detach);
    opens(&mut core, |view| view.settings.is_some());
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);

    // Detached, it was signed out.
    let first = SavedAccount {
        token: harness.server().token(harness.account()),
        ..online_beside(&harness, &data)
    };
    let store = || AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    let second = harness.server().account("Second");
    let second = SavedAccount {
        id: second.id,
        name: "Second".to_owned(),
        token: harness.server().token(second.id),
        ..first.clone()
    };
    be_host_stack::testing::make_organization(
        harness.url().to_owned(),
        second.token.clone(),
        be_host_stack::accounts::Me {
            account: second.id,
            identity: [9; 32],
            display_name: second.name.clone(),
            email: String::new(),
        },
        "Others",
    );
    store().save_account(&first).expect("it is kept");
    store().save_account(&second).expect("it is kept");
    store()
        .set_identity(&second, [9; 32])
        .expect("its keys are");

    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, |view| view.settings.is_some());
    core.ask(CoreCommand::AttachAccount);
    let choosing = |view: &CoreView| view.waits_for == Some(be_wasm_stack_api::CoreWait::Account);
    let accounts = opens(&mut core, choosing).accounts;
    let key = |name: &str| {
        let account = accounts.iter().find(|account| account.name == name);
        account.expect("it is offered").key.clone()
    };
    core.ask(CoreCommand::OpenAccount(key("Second")));
    let another = |shown: &be_wasm_stack_api::Compared| {
        let rows = shown.rows.iter();
        rows.filter(|row| row.arrives == Arrives::Another).count()
    };
    assert_ne!(another(&compared(&mut core)), 0);
    core.ask(CoreCommand::MoveFromAccount(key("Counter")));
    until(&mut core, || !store().taking().is_empty());
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);

    let mut core = started(&data, "Desk".to_owned());
    assert_eq!(another(&compared(&mut core)), 0);
    assert_eq!(store().taking(), []);
    core.ask(CoreCommand::AddAttached);
    let view = opens(&mut core, |view| view.settings.is_some());
    assert!(view.attaching.is_none());
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
