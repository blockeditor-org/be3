use super::*;

/// The holder merges a head another connection wrote while it holds nothing unsealed. The
/// merge holds nothing of the order the head it goes over lacks, but more content: it is not
/// marked as a seal, and a replica on that head reads it rather than take its id alone.
#[test]
fn a_merge_with_nothing_unsealed_is_not_taken_for_a_seal_of_the_head_it_goes_over() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    let mut first = CounterContent::default();
    first.apply(&Counter::add(1));
    let mut left = first.clone();
    left.apply(&Counter::add(10));
    let mut right = first.clone();
    right.apply(&Counter::add(100));
    let base = sim.publish_elsewhere(&first);
    let left = sim.publish_elsewhere(&left);
    // A head beside it, which the block has by the time the replica opens on the other.
    let right = {
        let manifest = sim
            .vault
            .write(
                SEALING,
                CounterContent::CONTENT_TYPE,
                be_lib_parts::Part::from(right.encode()),
            )
            .unwrap();
        sim.commit(manifest, vec![base])
    };
    sim.head = Some(right);
    sim.open_at(0, Some(left));
    sim.settle();

    let merged = sim.head.expect("a head");
    assert_eq!(count(&sim.head_content()), 111);
    assert_eq!(sim.commits[&merged].parents[0], right);
    assert_eq!(sim.commits[&merged].sealed_through, None);
    assert!(
        !matches!(
            sim.resume(Some(right), Some(right), sim.head, Some((0, 0))),
            Resume::Sealed { .. }
        ),
        "a replica on the head it merged is not told it is a seal of it"
    );

    // A replica on that head hears of it, and reads it.
    sim.open_at(1, Some(right));
    sim.settle();
    assert_eq!(count(&sim.content(1)), 111);
}
