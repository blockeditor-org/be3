use super::*;
use be_lib_parts::Manifest;

/// A block's every seal is a commit, so a long session reads far more of them than are kept.
#[test]
fn commits_kept_decoded_hold_no_more_than_they_may() {
    let store = store();
    let commits: Vec<CommitId> = (0..60_000)
        .map(|time| {
            let commit = Commit {
                parents: Vec::new(),
                manifest: Manifest {
                    content_type: CONTENT,
                    root: None,
                },
                author: AUTHOR,
                time,
                kind: CommitKind::Autosave,
                references: vec![AUTHOR; 4],
                metadata: vec![7; 200],
                change: None,
                sealed_through: None,
                ordered: None,
                unanswered: Vec::new(),
                log_through: None,
                rest: Default::default(),
            };
            store.put(KEY, &commit).expect("the commit is stored")
        })
        .collect();
    let before = held_bytes();
    let mut most = 0;
    for commit in commits {
        store.get(commit).expect("the commit is held");
        most = most.max(held_bytes() - before);
    }
    let may = DECODED_BYTES as isize;
    assert!(
        (may / 2..=may).contains(&most),
        "{most} bytes are held where {may} may be"
    );
}
