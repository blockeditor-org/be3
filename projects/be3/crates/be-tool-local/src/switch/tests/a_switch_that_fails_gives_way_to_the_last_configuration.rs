use super::*;

/// Runs `switching` in a directory of its own, where the machine's configuration is what `profile`
/// links to. Says whether it worked, and the configuration that runs then.
fn switched(name: &str, nixos_rebuild: &str) -> (bool, String) {
    let root = std::env::temp_dir().join(format!("be-switch-{}-{name}", std::process::id()));
    let programs = root.join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let profile = root.join("profile");
    std::os::unix::fs::symlink("last", &profile).unwrap();
    for (program, body) in [
        (
            "systemd-run",
            "while [ $1 != bash ]; do shift; done; \"$@\"",
        ),
        ("journalctl", ""),
        ("tar", ""),
        ("readlink", "/bin/readlink profile"),
        ("nixos-rebuild", nixos_rebuild),
    ] {
        use std::os::unix::fs::PermissionsExt;
        let path = programs.join(program);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", programs.display(), std::env::var("PATH").unwrap());
    let status = Command::new("sh")
        .args(["-c", &switching("api")])
        .current_dir(&root)
        .env("PATH", path)
        .status()
        .unwrap();
    let runs = std::fs::read_link(&profile).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    (status.success(), runs.display().to_string())
}

#[test]
fn a_switch_that_fails_gives_way_to_the_last_configuration() {
    let works = "ln -sfn new profile";
    let runs = |configuration: &str| configuration.to_owned();
    assert_eq!(switched("works", works), (true, runs("new")));
    let switches = |fails: &str| {
        let back = "\"switch --store-path last --no-reexec\") ln -sfn last profile";
        format!("case \"$*\" in {back};; *) {fails};; esac")
    };
    let fails = switches("ln -sfn new profile; exit 4");
    assert_eq!(switched("fails", &fails), (false, runs("last")));
    let builds_not = switches("exit 1");
    assert_eq!(switched("builds-not", &builds_not), (false, runs("last")));
}
