use super::*;

#[test]
fn a_files_grant_names_one_directory_directly_under_the_hosts() {
    let root = files_root("names");
    let mut pump = Pump::granting(Capabilities {
        net: None,
        files: Some(root.join("granted")),
        ..Capabilities::default()
    });
    let names = ["..", ".", "a/b", "", "/data", "C:", "a\\b"];
    let started = pump.run(async move {
        let mut started = Vec::new();
        for name in names {
            let instance = guest::sandbox::Instance::new(
                capabilities_app(),
                Config {
                    grants: vec![api::Grant::Files(name.to_owned())],
                    ..app_config()
                },
            );
            started.push((name, instance.started().await.unwrap()));
        }
        started
    });
    for (name, started) in started {
        if cfg!(windows) || !name.contains(['\\', ':']) {
            assert!(started.is_err(), "{name:?} names no directory of its own");
        }
    }
    let made: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(
        made.iter().all(|name| name == "granted"),
        "nothing was made beside the host's directory: {made:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
