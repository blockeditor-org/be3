use be_type_text::TextBlock;
use be_wasm_stack_api::AttachedTo;

use super::*;

/// A file of a local account whose content is lost is not added: that account stays on the device,
/// listed as the one whose files were added, until the other account is forgotten. Then it is one
/// like any other again.
#[test]
fn files_an_attach_cannot_bring_keep_their_account() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let (local, data) = local();
    online_beside(&harness, &data);
    let block = Uuid::now_v7();
    saved(&harness, &data, &local, block, &TextBlock::of("kept here"));
    std::fs::remove_dir_all(data.join("be-objects")).expect("what it holds is lost");

    let mut core = started(&data, "Desk".to_owned());
    settings_of(&mut core);
    core.ask(CoreCommand::AttachAccount);
    let choosing = |view: &CoreView| view.waits_for == Some(be_wasm_stack_api::CoreWait::Account);
    let key = opens(&mut core, choosing).accounts[0].key.clone();
    core.ask(CoreCommand::OpenAccount(key.clone()));
    let shown = compared(&mut core);
    assert_eq!(shown.rows.iter().filter(|row| row.stays()).count(), 1);
    core.ask(CoreCommand::AddAttached);

    let attached_to = |view: &CoreView| {
        let mut rows = view.accounts.iter();
        let local = rows.find(|row| row.server.is_none())?;
        Some(local.attached_to.clone())
    };
    let view = opens(&mut core, |view| view.settings.is_some());
    let to = AttachedTo {
        name: "Counter".to_owned(),
        stays: true,
    };
    assert_eq!(attached_to(&view), Some(Some(to)));
    core.ask(CoreCommand::ForgetAccount(key));
    let view = opens(&mut core, |view| view.accounts.len() == 1);
    assert_eq!(attached_to(&view), Some(None));
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
