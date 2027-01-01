use super::*;
use be_block_client::transfer::{SavedBlock, encode};
use be_block_content::BlockMetadata;
use be_block_graph::BlockParent;

const NOTES: usize = 30;

/// A file of a note that holds others, last one first, under ids of their own.
fn notes() -> Vec<u8> {
    let saved = |parent, name: &str| SavedBlock {
        id: Uuid::new_v4(),
        block_type: Uuid::from_u128(7),
        parent,
        metadata: BlockMetadata::named(name),
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    };
    let held = (0..NOTES).rev();
    let held = held.map(|note| saved(Some(0), &format!("Note {note:02}")));
    encode(std::iter::once(saved(None, "Year")).chain(held).collect())
}

/// The names a search for notes finds, once it finds them all and the server has them.
fn found() -> Vec<String> {
    let ask = Search {
        text: "note".to_owned(),
        most: 100,
        ..Search::default()
    };
    want_searches(Owner::Host, vec![ask.clone()]);
    crate::wait_until("found the notes by name", |shared| {
        let sent = shared.connected && shared.waiting == 0;
        let found = searched(&ask).filter(|found| sent && !found.listing)?;
        let names: Vec<String> = found.names.into_iter().map(|block| block.name).collect();
        (names.len() == 2 * NOTES).then_some(names)
    })
}

/// Each note of an import is a change of its own to the server, which takes them in the file's
/// order, so the last of the later import is the newest change.
#[test]
fn names_as_good_as_each_other_come_in_one_order_on_every_device() {
    let _types = be_host_staged::install_for_testing(&NAMED_TYPES);
    let harness = Harness::start();
    harness.connect();
    for _ in 0..2 {
        import(&notes(), BlockParent::Root, None).expect("the file imports");
        flush_and_send();
    }
    let once = (0..NOTES).map(|note| format!("Note {note:02}"));
    let both: Vec<String> = once.clone().chain(once).collect();
    assert_eq!(found(), both);
    start(harness.config(harness.directory.join("other device")));
    assert_eq!(found(), both);
}
