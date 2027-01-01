use be_host_testing::Harness;
use be_type_text::{TextBlock, TextContent};
use be_wasm_stack_api::{Arrives, CoreWait};

use super::*;

/// A local account's files are added to an account of a server once the person has seen which:
/// until then nothing of either shows or is sent, a restart goes on where it was, and Cancel opens
/// the local account as it was. Once all is sent the local account is gone from the device.
#[test]
fn a_local_account_is_attached_to_one_on_a_server() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = Harness::start();
    let (local, data) = local();
    let online = online_beside(&harness, &data);
    let mut core = started(&data, "Desk".to_owned());
    let settings = settings_of(&mut core);
    let block = Uuid::now_v7();
    stopped_over(
        core,
        &harness,
        &data,
        &local,
        block,
        &TextBlock::of("kept here"),
    );

    let mut core = started(&data, "Desk".to_owned());
    settings_of(&mut core);
    core.ask(CoreCommand::AttachAccount);
    let choosing = |view: &CoreView| view.waits_for == Some(CoreWait::Account);
    let view = opens(&mut core, choosing);
    assert_eq!(view.attaching.expect("one is attached").from, "Local");
    let [to] = &view.accounts[..] else {
        panic!("only the server's is offered: {:?}", view.accounts);
    };
    assert_eq!(to.name, online.name);

    core.ask(CoreCommand::CancelAttach);
    let view = opens(&mut core, |view| view.settings.is_some());
    assert_eq!(view.attaching, None);
    assert_eq!(view.settings.expect("they are shown").block, settings);

    core.ask(CoreCommand::AttachAccount);
    opens(&mut core, choosing);
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let mut core = started(&data, "Desk".to_owned());
    let key = opens(&mut core, choosing).accounts[0].key.clone();
    core.ask(CoreCommand::OpenAccount(key));
    let shown = compared(&mut core);
    assert!(
        shown
            .rows
            .iter()
            .any(|row| row.arrives == Arrives::MyFiles || row.arrives == Arrives::Workspace)
    );
    assert!(shown.rows.iter().all(|row| !row.stays()), "{shown:?}");
    assert_eq!(shown.lacks, 0);

    core.ask(CoreCommand::AddAttached);
    opens(&mut core, |view| view.settings.is_some());
    let kept = || {
        let store = AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
        store.accounts().expect("they are read")
    };
    until(&mut core, || kept().iter().all(|it| it.id != local.id));
    let there: TextContent = harness.elsewhere(block).expect("the server has it");
    assert_eq!(TextBlock::text(&there), "kept here");
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
