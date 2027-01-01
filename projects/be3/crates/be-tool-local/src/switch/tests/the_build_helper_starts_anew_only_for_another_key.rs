use super::*;

#[test]
fn the_build_helper_starts_anew_only_for_another_key() {
    let root = std::env::temp_dir().join(format!("be-kept-{}", std::process::id()));
    let programs = root.join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let systemctl = programs.join("systemctl");
    std::fs::write(
        &systemctl,
        format!(
            "#!/bin/sh\nif [ $1 = restart ]; then echo $2 >> {}/started; fi\n",
            root.display()
        ),
    )
    .unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&systemctl, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", programs.display(), std::env::var("PATH").unwrap());
    let secrets = root.join("secrets");
    let keep = |secret: &str| {
        let mut shell = Command::new("sh")
            .args(["-c", &kept(&secrets.display().to_string(), "key")])
            .env("PATH", &path)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        shell
            .stdin
            .take()
            .unwrap()
            .write_all(secret.as_bytes())
            .unwrap();
        assert!(shell.wait().unwrap().success());
        let started = std::fs::read_to_string(root.join("started")).unwrap_or_default();
        (
            std::fs::read_to_string(secrets.join("key")).unwrap(),
            started.lines().count(),
        )
    };
    assert_eq!(keep("one"), ("one".to_owned(), 1));
    assert_eq!(keep("one"), ("one".to_owned(), 1));
    assert_eq!(keep("another"), ("another".to_owned(), 2));
    std::fs::remove_dir_all(&root).unwrap();
}
