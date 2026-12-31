use super::*;
use be_block_content::ChildChange;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

/// Hits that a search leaves out take no place of one it finds, though every one of them is better.
#[test]
fn a_search_finds_a_hit_worse_than_all_that_it_leaves_out() {
    let harness = Harness::start();
    start(Config {
        local: true,
        server_url: String::new(),
        organization: Uuid::now_v7(),
        ..harness.config(harness.directory.join("local"))
    });
    let workspace = Uuid::new_v4();
    create(
        workspace,
        WorkspaceContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Orchard"),
        None,
        false,
    );
    wait_until("knew the folder's type", |_| {
        is_known(WorkspaceContent::CONTENT_TYPE)
    });
    let written = |text: &str| {
        let note = Uuid::new_v4();
        create(
            note,
            TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(workspace),
            be_block_content::BlockMetadata::named("Notes"),
            Some(TextBlock::of(text).written()),
            false,
        );
        assert!(made(change_child(
            workspace,
            WorkspaceContent::CONTENT_TYPE,
            ChildChange::Add(note)
        )));
        note
    };
    let better: Vec<Uuid> = (0..60).map(|_| written("Quinces ripen")).collect();
    let note = written(&"Of the trees behind the shed those late in autumn ripen last. ".repeat(3));
    flush();
    let ask = Search {
        text: "ripen".to_owned(),
        except: better,
        ..Search::default()
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until("found the one it does not leave out", |shared| {
        let answer = shared.search.answer(&ask)?;
        let found: Vec<Uuid> = answer.hits.iter().map(|hit| hit.block_id).collect();
        (answer.complete && found == [note]).then_some(())
    });
}
