use super::an_operation_adds_a_part_by_its_hash::Shelf;
use crate::wire::session_tag;

/// The tag of a small type's sessions, as every build gives it whatever compiled it and for
/// whatever platform: a journal is replayed by the builds that give its type the tag it was
/// written under. It changes only with the formats it covers, the journal's own among them.
#[test]
fn a_session_tag_is_the_same_in_every_build() {
    let tag: String = session_tag::<Shelf>()
        .0
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        tag,
        "53e66bbb6c92209d8ab7af263a2a948b364731f37adf5250ed7ab137ba4dbd2e"
    );
}
