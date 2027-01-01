use be_type_text::TextBlock;
use be_wasm_stack_api::{Detaching, LackingRow, NotCarried};

use super::*;

/// A file the server lost is named, and nothing is detached: Cancel opens the account as it was. As
/// nobody can have it any more, going on detaches the rest without it.
#[test]
fn a_detach_names_what_the_server_lost_and_goes_on_without_it() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let (lost, kept) = (Uuid::now_v7(), Uuid::now_v7());
    let saved = harness.save_elsewhere(lost, &TextBlock::of("lost"));
    harness.save_elsewhere(kept, &TextBlock::of("kept"));
    harness.server().lose_object(saved.hash());
    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, |view| view.company && view.settings.is_some());
    let lacking = |view: &CoreView| match &view.detaching {
        Some(Detaching::Lacking(rows)) => Some(rows.clone()),
        _ => None,
    };
    let named = |core: &mut Box<dyn Core>| {
        core.ask(CoreCommand::DetachAccount);
        asks_to_detach(core);
        core.ask(CoreCommand::Detach);
        let view = opens(core, |view| lacking(view).is_some());
        let lost = LackingRow {
            name: Some("lost".to_owned()),
            why: NotCarried::Lost,
        };
        assert_eq!(lacking(&view), Some(vec![lost]));
    };
    named(&mut core);
    core.ask(CoreCommand::CancelDetach);
    let view = opens(&mut core, |view| view.company && view.settings.is_some());
    assert_eq!(view.detaching, None);
    assert!(view.accounts.iter().all(|account| account.server.is_some()));

    named(&mut core);
    core.ask(CoreCommand::DetachAgain);
    let view = opens(&mut core, |view| view.settings.is_some());
    assert_eq!(view.detaching, None);
    assert!(view.accounts.iter().all(|account| account.server.is_none()));
    core.stop();
    be_host_stack::stop_and_wait();
    let text = alone_with(&harness, &data, kept);
    assert_eq!(text.as_deref(), Some("kept"));
    let _ = std::fs::remove_dir_all(&data);
}
