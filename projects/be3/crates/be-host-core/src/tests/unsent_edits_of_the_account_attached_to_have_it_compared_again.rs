use be_block_content::{BlockContent, BlockMetadata};
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_wasm_stack_api::Arrives;

use super::*;

/// What is shown stands until the person answers, whatever the account gets meanwhile, which adding
/// finds out. That an edit there was refused is told on the page, so the two are compared again as
/// how many were changes.
#[test]
fn unsent_edits_of_the_account_attached_to_have_it_compared_again() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = be_host_testing::Harness::start();
    let (local, data) = local();
    online_beside(&harness, &data);
    let block = Uuid::now_v7();
    saved(&harness, &data, &local, block, &TextBlock::of("kept here"));

    let mut core = started(&data, "Desk".to_owned());
    settings_of(&mut core);
    core.ask(CoreCommand::AttachAccount);
    let choosing = |view: &CoreView| view.waits_for == Some(be_wasm_stack_api::CoreWait::Account);
    let key = opens(&mut core, choosing).accounts[0].key.clone();
    core.ask(CoreCommand::OpenAccount(key));
    let shown = compared(&mut core);
    let there = |shown: &be_wasm_stack_api::Compared| {
        let mut rows = shown.rows.iter();
        rows.any(|row| row.arrives == Arrives::Changed)
    };
    assert!(!there(&shown), "{shown:?}");

    let make = |block, name| {
        let metadata = BlockMetadata::named(name);
        let kind = TextContent::CONTENT_TYPE;
        be_host_stack::create(block, kind, BlockParent::Root, metadata, None, false);
    };
    make(block, "there".to_owned());
    until(&mut core, || {
        harness.elsewhere::<TextContent>(block).is_some()
    });
    assert_eq!(compared(&mut core), shown, "it stands");

    make(Uuid::now_v7(), "n".repeat(70 * 1024));
    until(&mut core, || be_host_stack::status().unsent == 1);
    until(&mut core, || true);
    let again = |view: &CoreView| match view.attaching.as_ref().map(|it| &it.comparing) {
        Some(be_wasm_stack_api::Comparing::Done(compared)) => there(compared),
        _ => false,
    };
    opens(&mut core, again);
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
