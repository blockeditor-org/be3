use super::*;
use be_block_client::transfer::{SavedBlock, encode};
use be_block_content::BlockMetadata;
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::{FolderContent, WorkspaceContent};

/// More notes than a search reads of an index at first.
const NOTES: usize = 60;

/// A file of a folder of notes that all say `text`, last one first, under ids of their own.
fn notes(text: &str) -> Vec<u8> {
    let saved = |block_type, parent, name: &str| SavedBlock {
        id: Uuid::new_v4(),
        block_type,
        parent,
        metadata: BlockMetadata::named(name),
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    };
    let mut blocks = vec![saved(FolderContent::CONTENT_TYPE, None, "Year")];
    let mut listed = FolderContent::default();
    for note in (0..NOTES).rev() {
        let note = SavedBlock {
            content: Some(TextContent::new(&TextBlock::of(text).root()).encode()),
            ..saved(
                TextContent::CONTENT_TYPE,
                Some(0),
                &format!("Note {note:02}"),
            )
        };
        listed.apply(&listed.root().add(note.id));
        blocks.push(note);
    }
    blocks[0].references = listed.references();
    blocks[0].content = Some(listed.encode());
    encode(blocks)
}

/// Waits until a search for `text` shows the notes of these names, in this order.
fn shows(text: &str, names: &[String]) -> Uuid {
    let ask = Search {
        text: text.to_owned(),
        most: 50,
        ..Search::default()
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until(&format!("found {names:?}"), |shared| {
        let answer = shared.search.answer(&ask)?;
        let name = |hit: &be_sdk_api::SearchHit| shared.graph.get(hit.block_id)?.metadata.name();
        let found: Option<Vec<String>> = answer.hits.iter().map(name).collect();
        (answer.complete && found? == names).then(|| answer.hits[names.len() - 1].block_id)
    })
}

fn numbered(notes: impl Iterator<Item = usize>) -> Vec<String> {
    notes.map(|note| format!("Note {note:02}")).collect()
}

#[test]
fn hits_as_good_as_each_other_come_in_one_order_wherever_they_are_looked_for() {
    let harness = Harness::start();
    harness.connect();
    let workspace = Uuid::new_v4();
    let (kind, team) = (WorkspaceContent::CONTENT_TYPE, BlockMetadata::named("Team"));
    create(workspace, kind, BlockParent::Root, team, None, false);
    wait_until("knew the workspace's type", |_| is_known(kind));
    // Made at once, they come by name, whatever their ids.
    let last = ["rent", "water"].map(|text| {
        import(&notes(text), BlockParent::Block(workspace), None).expect("the file imports");
        shows(text, &numbered(0..20))
    });
    set_name(last[1], Some("Note 99".to_owned()));
    flush_and_send();
    // What changed since comes before them.
    let first = numbered([99].into_iter().chain(0..19));
    shows("water", &first);

    start(harness.config(harness.directory.join("other device")));
    shows("water", &first);
    shows("rent", &numbered(0..20));
}
