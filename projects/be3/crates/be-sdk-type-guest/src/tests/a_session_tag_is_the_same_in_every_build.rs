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
        "c1c68535b9709246dd237c6a1b0df40fe270a55186bb9bb8f963f84a4d95ec6b"
    );
}
