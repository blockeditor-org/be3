use super::*;

/// What of the edits one side holds unanswered the other side counts, once a seal trimmed them:
/// by the state that seal left and the entries since, past what the common commit counts itself.
#[test]
fn what_the_order_took_past_the_common_commit_is_told_by_origin() {
    let shared = |after, to| SharedEntries {
        order: ORDER,
        after: Some((0, after)),
        through: (0, after),
        unanswered: vec![edits(7, 3), edits(8, 2)],
        to,
    };
    let journal = |run, origins| Journal {
        run: Run {
            order: ORDER,
            number: run,
        },
        tag: be_lib_parts::Hash::of(b""),
        base: JournalBase {
            commit: None,
            sequence: 5,
            state: be_wasm_schema::encode(&BaseState {
                origins,
                ..BaseState::default()
            })
            .expect("the state encodes"),
            parts: Vec::new(),
        },
        entries: vec![entry(6, 7, 3), entry(7, 8, 2)],
        lost: false,
    };
    let sealed = vec![(7, 2, (0, 4)), (8, 1, (0, 2))];
    let of = |after, to, run| taken(&shared(after, to), &journal(run, sealed.clone()), run);

    assert_eq!(of(1, (0, 5), 0), Some(vec![(7, 2), (8, 1)]));
    assert_eq!(of(1, (0, 6), 0), Some(vec![(7, 3), (8, 1)]));
    // The common commit holds what was numbered by what it counts.
    assert_eq!(of(2, (0, 5), 0), Some(vec![(7, 2), (8, 0)]));
    // A run that starts amid the entries numbers them on; a later one starts over.
    assert_eq!(of(1, (1, 6), 0), Some(vec![(7, 3), (8, 1)]));
    assert_eq!(of(1, (0, 7), 1), Some(vec![(7, 2), (8, 1)]));
    // A seal that names as many origins as it keeps may have left one out.
    let full = (0..BaseState::KEPT_ORIGINS as u64).map(|of| (100 + of, 1, (0, 1)));
    let full = taken(&shared(1, (0, 5)), &journal(0, full.collect()), 0);
    assert_eq!(full, None);
}
