use super::*;
use be_block_client::transfer::{SavedBlock, encode};
use be_block_content::{BlockMetadata, NAME};
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::{FolderContent, WorkspaceContent};

/// Two notes of one name in folders of their own, one of which another device renames: no edit
/// of a note, and nothing else, has the search looked at again.
#[test]
fn hits_go_by_the_names_read_after_they_were_shown() {
    let harness = Harness::start();
    harness.connect();
    let workspace = Uuid::new_v4();
    let (kind, team) = (WorkspaceContent::CONTENT_TYPE, BlockMetadata::named("Team"));
    create(workspace, kind, BlockParent::Root, team, None, false);
    wait_until("knew the workspace's type", |_| is_known(kind));
    let saved = |block_type, parent, name: &str| SavedBlock {
        id: Uuid::new_v4(),
        block_type,
        parent,
        metadata: BlockMetadata::named(name),
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    };
    let folder = |parent, name, holds: &[Uuid]| {
        let mut listed = FolderContent::default();
        for block in holds {
            listed.apply(&listed.root().add(*block));
        }
        SavedBlock {
            references: listed.references(),
            content: Some(listed.encode()),
            ..saved(FolderContent::CONTENT_TYPE, parent, name)
        }
    };
    let note = |folder| SavedBlock {
        content: Some(TextContent::new(&TextBlock::of("Rent").root()).encode()),
        ..saved(TextContent::CONTENT_TYPE, Some(folder), "Budget")
    };
    let notes = [note(1), note(2)];
    let years = ["1990", "1991"];
    let held = [0, 1].map(|at| folder(Some(0), years[at], &[notes[at].id]));
    let top = folder(None, "Years", &[held[0].id, held[1].id]);
    let [first, second] = held;
    let file = encode([vec![top, first, second], notes.into()].concat());
    import(&file, BlockParent::Block(workspace), None).expect("the file imports");

    let ask = Search {
        text: "rent".to_owned(),
        most: 50,
        ..Search::default()
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    // Waits until the hits are the notes in the folders of these names, in this order, and
    // answers the folders.
    let shown = |folders: [&str; 2]| {
        crate::wait_until(&format!("found what is in {folders:?}"), |shared| {
            let peer = shared.peer.as_ref()?;
            let answer = shared.search.answer(&ask).filter(|_| shared.waiting == 0)?;
            let hits = answer.hits.iter().map(|hit| {
                let folder = peer.known_summary(hit.block_id)?.parent?.block()?;
                let named = peer.metadata(&peer.known_summary(folder)?).ok()?.name()?;
                Some((named, folder))
            });
            let hits: Vec<_> = hits.collect::<Option<_>>()?;
            let found = hits.iter().map(|(folder, _)| &**folder).eq(folders);
            (answer.complete && found).then(|| hits[0].1)
        })
    };
    let renamed = shown(["1990", "1991"]);

    let other = Device::online(&harness);
    let peer = std::sync::Arc::clone(&other.peer.borrow());
    let defined = other.runtime.block_on(peer.define(renamed, |metadata| {
        metadata.insert(&NAME, &"1992".to_owned())
    }));
    defined.expect("the other device renames the folder");
    shown(["1991", "1992"]);
}
