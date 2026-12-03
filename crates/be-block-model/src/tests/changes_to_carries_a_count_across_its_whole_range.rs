use super::*;

/// A count changed from its least value to its greatest, or back, reads as it: the difference
/// is more than one add carries.
#[test]
fn changes_to_carries_a_count_across_its_whole_range() {
    for (held, wanted) in [
        (i64::MIN, i64::MAX),
        (i64::MAX, i64::MIN),
        (-1, i64::MAX),
        (3, 3),
    ] {
        let document = Document::new(&Everything {
            count: Count(held),
            ..Everything::default()
        });
        let wanted = Document::new(&Everything {
            count: Count(wanted),
            ..Everything::default()
        });
        assert_eq!(
            changed_to(&document, &wanted).root().count,
            wanted.root().count
        );
    }
}
