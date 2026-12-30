use super::*;

use be_sdk_api::Revision;
use services::ListedRevisions;

fn revision(commit: u8, time: i64, current: bool) -> Revision {
    Revision {
        commit: [commit; 32],
        time,
        current,
        name: None,
    }
}

/// A block's revisions listed again after the last page sent are sent only the revisions new or
/// changed and the commits gone; asked after any other page, or none, they are sent whole.
#[test]
fn revisions_listed_again_are_sent_only_what_changed() {
    let listed = ListedRevisions::default();
    let block = uuid::Uuid::from_u128(1);
    let first = listed.page(block, None, vec![revision(1, 10, true)]);
    assert!(first.whole);
    assert_eq!(first.revisions, [revision(1, 10, true)]);

    let saved = listed.page(
        block,
        Some(first.sequence),
        vec![revision(2, 20, true), revision(1, 10, false)],
    );
    assert!(!saved.whole);
    assert!(saved.sequence > first.sequence);
    assert_eq!(
        saved.revisions,
        [revision(2, 20, true), revision(1, 10, false)],
        "the new revision, and the one no longer current"
    );
    assert!(saved.removed.is_empty());

    let thinned = listed.page(
        block,
        Some(saved.sequence),
        vec![revision(3, 30, true), revision(2, 20, false)],
    );
    assert_eq!(
        (thinned.whole, thinned.revisions, thinned.removed),
        (
            false,
            vec![revision(3, 30, true), revision(2, 20, false)],
            vec![[1; 32]]
        )
    );

    let stale = listed.page(block, Some(first.sequence), vec![revision(3, 30, true)]);
    assert!(
        stale.whole,
        "asked after a page not the last, the list is sent whole"
    );
    let other = listed.page(uuid::Uuid::from_u128(2), Some(stale.sequence), Vec::new());
    assert!(
        other.whole,
        "another block's sequence names no page of this one"
    );
}
