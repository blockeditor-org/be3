use be_block::FilesSection;
use be_block_content::VIEW_TYPE;
use be_host_testing::Harness;
use be_wasm_stack_api::{CoreWait, CoreView};

use super::*;

/// Both accounts have the sections of their own, and so has each device of one the same: once the
/// files are in the server's account it has one of each, which another device of it finds.
#[test]
fn attaching_an_account_adds_no_second_section_of_the_files() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let harness = Harness::start();
    let sections = |organization, account| {
        FilesSection::ALL.map(|section| section.block(organization, account))
    };
    let theirs = sections(harness.organization(), harness.account());
    let has_sections = |core: &mut Box<dyn Core>, blocks: [Uuid; 3]| {
        let settings = settings_of(core);
        until(core, || {
            let status = be_host_stack::status();
            let mut blocks = blocks.iter();
            status.waiting == 0
                && blocks.all(|block| be_host_stack::node(*block).is_some())
        });
        be_host_stack::query(be_host_stack::Query::References(settings))
            .iter()
            .filter(|node| node.block_type == VIEW_TYPE)
            .filter(|node| blocks.contains(&node.id))
            .count()
    };
    let closed = |mut core: Box<dyn Core>| {
        core.stop();
        be_host_stack::stop_and_wait();
    };
    let elsewhere = kept_account(&harness);
    for device in ["Laptop", "Phone"] {
        let mut core = started(&elsewhere, device.to_owned());
        assert_eq!(has_sections(&mut core, theirs), 2);
        closed(core);
    }

    let (local, data) = local();
    online_beside(&harness, &data);
    let mut core = started(&data, "Desk".to_owned());
    let own = sections(local.id, local.id);
    assert_eq!(has_sections(&mut core, own), 2);
    core.ask(CoreCommand::AttachAccount);
    let choosing = |view: &CoreView| view.waits_for == Some(CoreWait::Account);
    let key = opens(&mut core, choosing).accounts[0].key.clone();
    core.ask(CoreCommand::OpenAccount(key));
    let shown = compared(&mut core);
    assert!(shown.rows.iter().all(|row| !row.stays()), "{shown:?}");
    core.ask(CoreCommand::AddAttached);
    opens(&mut core, |view| view.settings.is_some());
    assert_eq!(has_sections(&mut core, theirs), 2);
    for block in own {
        be_host_stack::query(be_host_stack::Query::Block(block));
        until(&mut core, || {
            be_host_stack::ready(be_host_stack::Query::Block(block))
        });
        assert!(be_host_stack::node(block).is_none(), "it stayed behind");
    }
    closed(core);
    for data in [elsewhere, data] {
        let _ = std::fs::remove_dir_all(&data);
    }
}
