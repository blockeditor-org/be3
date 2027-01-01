use super::*;

/// Undo beside what was told takes back exactly that, whatever was done since, which the keys go on
/// with.
#[test]
fn what_was_done_to_the_files_is_told_with_undo_beside_it() {
    let mut fixture = editor();
    let [dragged, deleted] = acts(&mut fixture);
    let told = fixture.test.take_offers();
    let said: Vec<&str> = told.iter().map(|notice| &*notice.message).collect();
    assert_eq!(
        said,
        [
            "2 blocks moved to Folder",
            "\u{201c}Third\u{201d} moved to Recently Deleted",
            "Renamed to \u{201c}Last\u{201d}",
        ]
    );
    let offers: Vec<u64> = told
        .iter()
        .filter_map(|notice| notice.offer.as_ref())
        .map(|offer| offer.id)
        .collect();

    fixture.test.take_up_offer(offers[1]);
    let (asked, undone, reply) = step_asked(&mut fixture).expect("the delete is taken back");
    assert_eq!((asked, undone), (deleted, true));
    answer_step(&mut fixture, reply, Stepped::Made);

    let (renamed, undone) = step(&mut fixture, Key::Z, Stepped::Made).expect("the name is last");
    assert_eq!((renamed.len(), undone), (1, true));
    let undo = Some((dragged, true));
    assert_eq!(step(&mut fixture, Key::Z, Stepped::Made), undo);
    fixture.test.take_up_offer(offers[0]);
    assert!(
        step_asked(&mut fixture).is_none(),
        "it is taken back already"
    );
}
