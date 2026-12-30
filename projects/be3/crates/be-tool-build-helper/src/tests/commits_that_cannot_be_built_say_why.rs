use super::*;

#[test]
fn commits_that_cannot_be_built_say_why() {
    let host = host("commits");
    git(&host, &["init", "-q", "-b", "main"]);
    let old = commit(&host, "README", "old");
    let new = commit(&host, "projects/be3/buck/program/BUCK", "targets");
    host.prepare().unwrap();
    git(&host, &["checkout", "-q", "-b", "gone"]);
    let gone = commit(&host, "README", "gone");
    assert!(
        host.allowed(&gone).is_ok(),
        "a branch pushed since is found"
    );
    git(&host, &["checkout", "-q", "main"]);
    git(&host, &["branch", "-q", "-D", "gone"]);

    let never = |commit: &str| match host.allowed(commit) {
        Err(Refused::Never(why)) => why,
        _ => panic!("{commit} is not refused"),
    };
    assert!(host.allowed(&new).is_ok());
    assert!(never(&old).contains("before 18 December"));
    assert!(never(&gone).contains("its branch is gone"));
    assert!(never(COMMIT).contains("its branch is gone"));

    // `git branch --contains` fails on a tree, which says nothing about its branches.
    let tree = git(&host, &["rev-parse", "HEAD^{tree}"]);
    assert!(matches!(host.allowed(&tree), Err(Refused::Later(_))));

    fs::remove_dir_all(directory(&host).join("origin")).unwrap();
    assert!(matches!(host.allowed(&new), Err(Refused::Later(_))));
    fs::remove_dir_all(directory(&host)).unwrap();
}
