use be_type_text::TextBlock;

use super::*;

/// The account open is told what detaching takes and leaves before any of it is done, its own files
/// alone open, and Cancel opens it as it was, in its company. Detached, this device has a local
/// account with all its files, those it had never opened too, and the other is gone from it.
#[test]
fn an_account_detached_has_its_files_here_and_goes_on_alone() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let block = Uuid::now_v7();
    harness.save_elsewhere(block, &TextBlock::of("written elsewhere"));

    let mut core = started(&data, "Desk".to_owned());
    let in_company = |view: &CoreView| view.company && view.settings.is_some();
    opens(&mut core, in_company);
    core.ask(CoreCommand::DetachAccount);
    let leaves = asks_to_detach(&mut core);
    assert_eq!(leaves.companies, ["Counters"]);
    assert!(leaves.files > 0, "{leaves:?}");
    core.ask(CoreCommand::CancelDetach);
    assert_eq!(opens(&mut core, in_company).detaching, None);

    core.ask(CoreCommand::DetachAccount);
    asks_to_detach(&mut core);
    core.ask(CoreCommand::Detach);
    let view = opens(&mut core, |view| view.settings.is_some());
    assert_eq!(view.detaching, None);
    core.stop();
    be_host_stack::stop_and_wait();
    let text = alone_with(&harness, &data, block);
    assert_eq!(text.as_deref(), Some("written elsewhere"));
    let _ = std::fs::remove_dir_all(&data);
}
