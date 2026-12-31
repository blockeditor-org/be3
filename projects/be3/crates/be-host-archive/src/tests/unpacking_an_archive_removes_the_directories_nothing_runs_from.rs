use super::*;

#[cfg(target_os = "linux")]
#[test]
fn unpacking_an_archive_removes_the_directories_nothing_runs_from() {
    let scratch =
        std::env::temp_dir().join(format!("program-archive-unused-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    let staged = scratch.join("staged");
    fs::create_dir_all(&staged).unwrap();
    fs::copy("/bin/sleep", staged.join("sleep")).unwrap();
    let out = scratch.join("buck-out");
    fs::create_dir_all(&out).unwrap();
    let archives = ["one", "two"].map(|name| out.join(format!("{name}.programz")));
    for archive in &archives {
        pack(&staged, archive).unwrap();
    }

    let one = unpacked(&archives[0], &[]).unwrap();
    let mut running = std::process::Command::new(one.join("sleep"))
        .arg("600")
        .spawn()
        .unwrap();
    let apps = one.parent().unwrap();
    let unpacking = apps.join(format!("three-0.{}", std::process::id()));
    let interrupted = apps.join(format!("three-0.{}", running.id()));
    fs::create_dir(&unpacking).unwrap();
    fs::create_dir(&interrupted).unwrap();
    let two = unpacked(&archives[1], &[]).unwrap();
    assert!(one.join("sleep").is_file());
    assert!(interrupted.is_dir());

    running.kill().unwrap();
    running.wait().unwrap();
    assert_eq!(unpacked(&archives[1], &[]).unwrap(), two);
    assert!(!one.exists());
    assert!(!one.with_extension("stamp").exists());
    assert!(!interrupted.exists());
    assert!(unpacking.is_dir());
    assert!(two.join("sleep").is_file());
    fs::remove_dir_all(&scratch).unwrap();
}
