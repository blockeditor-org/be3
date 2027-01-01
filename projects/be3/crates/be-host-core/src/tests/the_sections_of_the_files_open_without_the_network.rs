use be_block::FilesSection;
use be_block_content::NAME;
use be_sdk_api::{AccessLevel, BlockQuery};

use super::*;

/// An account that never had a server has the blocks its sections of the files open by from its
/// first start, and the same ones after a restart. An editor is told of one it asks for by its id,
/// as of one it can't change, and no list shows it.
#[test]
fn the_sections_of_the_files_open_without_the_network() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let _harness = be_host_testing::Harness::start();
    let (account, data) = local();
    for _start in 0..2 {
        let mut core = started(&data, "Desk".to_owned());
        let settings = settings_of(&mut core);
        let blocks = FilesSection::ALL.map(|section| section.block(account.id, account.id));
        until(&mut core, || {
            let mut blocks = blocks.iter();
            blocks.all(|block| be_host_stack::node(*block).is_some())
        });
        for (section, block) in FilesSection::ALL.into_iter().zip(blocks) {
            let told = be_host_stack::app_graph::answer(BlockQuery::Block(block.into()));
            let [info] = &told[..] else {
                panic!("{section:?} is found by its id: {told:?}");
            };
            assert_eq!(info.access, AccessLevel::View);
            assert_eq!(
                be_host_stack::may_fill(block),
                section == FilesSection::Unfiled,
                "only Unfiled holds what is put there"
            );
            let named = be_host_stack::node(block).and_then(|node| node.metadata.get(&NAME));
            assert_eq!(named.as_deref(), Some(section.name()));
        }
        for list in [
            BlockQuery::Roots,
            BlockQuery::References(settings.into()),
            BlockQuery::Children(settings.into()),
        ] {
            let told = be_host_stack::app_graph::answer(list);
            assert!(
                !told
                    .iter()
                    .any(|info| blocks.contains(&info.block_id.into()))
            );
        }
        core.stop();
        be_host_stack::stop_and_wait();
    }
    let _ = std::fs::remove_dir_all(&data);
}
