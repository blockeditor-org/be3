use super::*;

/// A document follows another over what it does not read, either way, and an edit made of the
/// difference (`changes_to`) leaves that alone.
#[test]
fn a_document_follows_another_over_an_entry_it_cannot_read() {
    let block = Uuid::from_u128(7);
    let newer = held([
        (1, NewerCell::Number(1)),
        (2, NewerCell::Linked(block.into())),
    ]);
    let other = held([
        (1, NewerCell::Number(1)),
        (2, NewerCell::Linked(Uuid::from_u128(8).into())),
    ]);
    let older = held([(1, NewerCell::Number(3)), (2, NewerCell::Number(4))]);
    for (from, to) in [
        (&newer, &older),
        (&older, &newer),
        (&newer, &other),
        (&newer, &held([])),
    ] {
        let mut following = from.clone();
        following.follow(to);
        assert_eq!(following.to_bytes(), to.to_bytes());
        assert_eq!(following.root(), to.root());
    }

    let mut edited = newer.clone();
    edited.apply(&Edit(newer.changes_to(&older)));
    let expected = held([
        (1, NewerCell::Number(3)),
        (2, NewerCell::Linked(block.into())),
    ]);
    assert_eq!(edited.to_bytes(), expected.to_bytes());
}
