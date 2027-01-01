use crate::relay::{RUNNING, clear_old};

#[test]
fn only_copies_no_relay_runs_from_are_deleted() {
    let tools = std::env::temp_dir().join(format!("be3-relay-copies-{}", std::process::id()));
    let [ours, old, running, other] =
        ["re-relay-1", "re-relay-2", "re-relay-3", "buck2"].map(|name| tools.join(name));
    for copy in [&ours, &old, &running, &other] {
        std::fs::create_dir_all(copy).unwrap();
        std::fs::write(copy.join(RUNNING), "").unwrap();
    }
    let held = std::fs::File::open(running.join(RUNNING)).unwrap();
    held.lock_shared().unwrap();
    clear_old(&tools, &ours);
    let left = [&ours, &old, &running, &other].map(|copy| copy.exists());
    std::fs::remove_dir_all(&tools).unwrap();
    assert_eq!(left, [true, false, true, true]);
}
