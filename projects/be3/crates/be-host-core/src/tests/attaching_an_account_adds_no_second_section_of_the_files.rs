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
    let theirs = sections(harness.personal(), harness.account());
    let has_sections = |core: &mut Box<dyn Core>, blocks: [Uuid; 3]| {
        let settings = settings_of(core);
        until(core, || {
            let status = be_host_stack::status();
            let mut blocks = blocks.iter();
            status.waiting == 0
                && blocks.all(|block| be_host_stack::node(*block).is_some())
        });
        let views = blocks.iter().filter(|block| {
            let node = be_host_stack::node(**block).expect("it is there");
            node.content_type == VIEW_TYPE
                && node.parent == Some(be_block_graph::BlockParent::Block(settings))
        });
        assert_eq!(views.count(), 2, "all but Unfiled lie in the settings");
        settings
    };
    let closed = |mut core: Box<dyn Core>| {
        core.stop();
        be_host_stack::stop_and_wait();
    };
    let (local, data) = local();
    let online = SavedAccount {
        last_organization_id: Some(harness.personal()),
        ..online_beside(&harness, &data)
    };
    let [laptop, phone] = [(); 2].map(|()| kept(&online, harness.identity()));
    let settings = [&laptop, &phone].map(|data| {
        let mut core = started(data, "Other".to_owned());
        let settings = has_sections(&mut core, theirs);
        closed(core);
        settings
    });
    assert_eq!(settings[0], settings[1]);

    let mut core = started(&data, "Desk".to_owned());
    let own = sections(local.id, local.id);
    has_sections(&mut core, own);
    core.ask(CoreCommand::AttachAccount);
    let choosing = |view: &CoreView| view.waits_for == Some(CoreWait::Account);
    let key = opens(&mut core, choosing).accounts[0].key.clone();
    core.ask(CoreCommand::OpenAccount(key));
    let shown = compared(&mut core);
    assert!(shown.rows.iter().all(|row| !row.stays()), "{shown:?}");
    core.ask(CoreCommand::AddAttached);
    opens(&mut core, |view| view.settings.is_some());
    assert_eq!(has_sections(&mut core, theirs), settings[0]);
    for block in own {
        assert!(be_host_stack::node(block).is_none(), "it stayed behind");
    }
    closed(core);
    for data in [laptop, phone, data] {
        let _ = std::fs::remove_dir_all(&data);
    }
}
