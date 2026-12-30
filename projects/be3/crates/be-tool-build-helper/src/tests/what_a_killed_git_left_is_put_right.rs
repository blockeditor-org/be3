use super::*;

#[test]
fn what_a_killed_git_left_is_put_right() {
    let mut host = host("killed");
    git(&host, &["init", "-q", "-b", "main"]);
    let new = commit(&host, "projects/be3/buck/program/BUCK", "targets");
    // A clone that was cut short.
    let half = host.checkout.with_extension("new");
    fs::create_dir_all(half.join(".git/objects")).unwrap();
    host.prepare().unwrap();
    assert!(host.allowed(&new).is_ok());
    assert!(!half.exists());

    // A checkout and a fetch that were.
    let git = host.checkout.join(".git");
    for lock in ["index.lock", "refs/remotes/origin/main.lock"] {
        fs::write(git.join(lock), "").unwrap();
    }
    host.prepare().unwrap();
    assert!(!git.join("index.lock").exists());
    assert!(!git.join("refs/remotes/origin/main.lock").exists());

    // A checkout that was cut short while the service went on, beside a fetch. This one is there, and has
    // no ./scripts/buck.
    let fetching = git.join("refs/remotes/origin/main.lock");
    for lock in [&git.join("index.lock"), &git.join("HEAD.lock"), &fetching] {
        fs::write(lock, "").unwrap();
    }
    let failed = host.build(&new, &log(&host)).unwrap_err();
    assert!(failed.contains("scripts/buck"), "{failed}");
    assert!(fetching.exists());
    fs::remove_file(fetching).unwrap();

    host.limits.git = 0;
    let failed = host.build(&new, &log(&host)).unwrap_err();
    assert!(failed.contains("scripts/buck"), "{failed}");
    assert!(git.exists(), "a clone that grew too large is made again");
    let targets = host.checkout.join("projects/be3/buck/program/BUCK");
    assert!(!targets.exists());
    fs::remove_dir_all(directory(&host)).unwrap();
}
