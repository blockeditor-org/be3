use super::*;

#[test]
fn a_granted_instance_reaches_the_network_sleeps_and_keeps_files_without_its_spawner() {
    let root = files_root("granted");
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        files: Some(root.clone()),
        ..Capabilities::default()
    });
    let reports = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![
                    api::Grant::Net,
                    api::Grant::Timers,
                    api::Grant::Files("stack".to_owned()),
                ],
                ..app_config()
            },
        );
        instance.started().await.unwrap().expect("the guest starts");
        reports(
            &instance,
            &[
                "socket wss://example.com/api/be",
                "fetch https://example.com/",
                "sleep 5",
                "file notes kept here",
            ],
        )
        .await
    });
    assert_eq!(
        reports,
        [
            "heard granted hello",
            "fetched 200 granted",
            "slept",
            "wrote kept here"
        ],
        "each call was answered by the host, and only the reports reached the spawner"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("stack/notes")).unwrap(),
        "kept here",
        "the file is in the directory kept for the grant's name"
    );
    let _ = std::fs::remove_dir_all(&root);
}
