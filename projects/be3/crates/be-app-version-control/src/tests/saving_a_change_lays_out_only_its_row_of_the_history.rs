use super::*;

fn saved(count: usize) -> VersionStatus {
    let log = (0..count).rev().map(|index| {
        let mut commit = history().remove(0);
        commit.id[..8].copy_from_slice(&(index as u64).to_le_bytes());
        commit.message = format!("Change {index}");
        commit
    });
    VersionStatus {
        branches: branches(),
        log: log.collect(),
        ..VersionStatus::default()
    }
}

/// How many nodes a frame places when a change is saved on top of `count` others.
fn placed_by_a_change(count: usize) -> usize {
    let mut editor = repository(Repository::default(), saved(count));
    editor.set_version_status(saved(count + 1));
    editor.step(Vec::new());
    let placed = editor.document().performance().latest().work.placed;
    placed
}

#[test]
fn saving_a_change_lays_out_only_its_row_of_the_history() {
    let placed = placed_by_a_change(50);
    assert!(placed > 0, "the change saved shows");
    assert_eq!(placed_by_a_change(90), placed);
}
