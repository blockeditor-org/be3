use super::*;

use be_type_example_counter::CounterContent;

/// An editor holds two replicas of a block in two content types, the earlier of one the host
/// does not link: once the later ends, its link goes rather than send the earlier a snapshot of
/// the later's type.
#[test]
fn an_earlier_replica_of_a_type_the_host_does_not_link_hears_nothing_of_the_later_ones() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let mut editor = Editor::open(Uuid::new_v4(), CounterContent::CONTENT_TYPE);
    let (block, _) = saved_counter();
    let linked = |editor: &Editor| {
        editor.forwarded.serving.blocks[&editor.instance]
            .watched
            .get(&block)
            .map(|link| link.content_type)
    };
    let unlinked = Uuid::new_v4();
    editor.replica(block, unlinked);
    assert_eq!(linked(&editor), None, "the host links no {unlinked}");

    let (later, _) = editor.replica_again(block, CounterContent::CONTENT_TYPE);
    assert_eq!(linked(&editor), Some(CounterContent::CONTENT_TYPE));
    editor.let_go(later);
    assert_eq!(linked(&editor), None, "the later replica's link went");
    assert!(editor.from_replica(block).is_empty());
}
