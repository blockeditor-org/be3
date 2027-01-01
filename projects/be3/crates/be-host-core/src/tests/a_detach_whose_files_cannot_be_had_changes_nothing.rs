use be_type_text::TextBlock;
use be_wasm_stack_api::{Detaching, LackingRow, NotCarried};

use super::*;

/// A file that can't be had whole is named, and nothing is detached: Cancel opens the account as it
/// was.
#[test]
fn a_detach_whose_files_cannot_be_had_changes_nothing() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let saved = harness.save_elsewhere(Uuid::now_v7(), &TextBlock::of("lost"));
    harness.server().lose_object(saved.hash());
    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, |view| view.company && view.settings.is_some());
    core.ask(CoreCommand::DetachAccount);
    asks_to_detach(&mut core);
    core.ask(CoreCommand::Detach);
    let lacking = |view: &CoreView| match &view.detaching {
        Some(Detaching::Lacking(rows)) => Some(rows.clone()),
        _ => None,
    };
    let view = opens(&mut core, |view| lacking(view).is_some());
    let lost = LackingRow {
        name: Some("lost".to_owned()),
        why: NotCarried::Damaged,
    };
    assert_eq!(lacking(&view), Some(vec![lost]));
    core.ask(CoreCommand::DetachAgain);
    opens(&mut core, |view| lacking(view).is_some());

    core.ask(CoreCommand::CancelDetach);
    let view = opens(&mut core, |view| view.company && view.settings.is_some());
    assert_eq!(view.detaching, None);
    assert!(view.accounts.iter().all(|account| account.server.is_some()));
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
