use crate::buck::OwnDirectory;

#[test]
fn a_killed_runs_files_go_when_the_next_starts() {
    let root = std::env::temp_dir().join(format!("be3-own-directory-{}", std::process::id()));
    let runs = root.join("runs");
    let [killed, running] = ["killed", "running"].map(|name| runs.join(name));
    for run in [&killed, &running] {
        std::fs::create_dir_all(run).unwrap();
        std::fs::write(run.join("alive"), "").unwrap();
    }
    let alive = std::fs::File::open(running.join("alive")).unwrap();
    alive.lock().unwrap();

    let own = OwnDirectory::within(&runs).unwrap();
    let log = own.file("test.log");
    std::fs::write(&log, "").unwrap();
    let kept = [killed.exists(), running.exists()];
    drop(own);
    let left = log.exists();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(kept, [false, true]);
    assert!(!left, "a run's own files go as it ends");
}
