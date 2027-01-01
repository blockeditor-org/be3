use super::*;

/// Two devices each seal the order on one commit, keeping one stash: what the head sealed past
/// this side is news to it, so a merge starts from what this side holds, not from the head.
#[test]
fn resuming_beside_a_seal_that_keeps_the_same_stash_merges_from_the_lesser() {
    let commits = commits();
    let base = write(&commits, "base\n", 1_000, None);
    let stash = write(&commits, "kept\n", 1_500, Some(base));
    let sealed = |sequence: u64| {
        let text = format!("the order through {sequence}\n");
        let manifest = commits
            .vault()
            .write(KEY, CONTENT, text.as_bytes())
            .unwrap();
        let commit = Commit::new(manifest, AUTHOR, 2_000)
            .with_parents(vec![base, stash])
            .with_kind(CommitKind::Merge)
            .with_sealed_through(Some(SealedThrough {
                run: be_block_commit::Run {
                    order: 0,
                    number: 0,
                },
                sequence,
                offline: false,
            }));
        commits.put(KEY, &commit).unwrap()
    };
    let (ours, theirs) = (sealed(4), sealed(5));

    assert_eq!(
        resume(&commits, Some(ours), Some(theirs), Some(base)).unwrap(),
        Resume::Merge {
            base: Some(ours),
            ours,
            theirs,
            unanswered: Vec::new(),
        }
    );
}
