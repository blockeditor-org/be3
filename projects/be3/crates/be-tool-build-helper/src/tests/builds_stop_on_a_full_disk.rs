use super::*;

use std::{
    process::Command,
    time::{Duration, Instant},
};

use crate::host::Stop;

#[test]
fn builds_stop_on_a_full_disk() {
    let mut host = host("full");
    for output in ["buck-out", "target/tools"] {
        fs::create_dir_all(host.checkout.join(output)).unwrap();
    }
    host.limits.free_to_begin = u64::MAX;

    let refused = host.build(COMMIT, &log(&host)).unwrap_err();
    assert!(refused.contains("disk is too full"), "{refused}");
    let left = fs::read_dir(&host.checkout).unwrap();
    assert_eq!(left.count(), 0, "what builds left there is deleted first");

    let mut command = Command::new("sleep");
    let stop = Stop {
        at: Instant::now() + Duration::from_secs(3600),
        free: u64::MAX,
    };
    let stopped = host.run(command.arg("1000"), &stop, &mut |_| {});
    let why = stopped.unwrap_err();
    assert!(why.contains("disk is too full"), "{why}");
    fs::remove_dir_all(directory(&host)).unwrap();
}
