use super::*;

#[test]
fn an_instance_is_refused_what_it_was_not_granted() {
    let root = files_root("refused");
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        files: Some(root.clone()),
        ..Capabilities::default()
    });
    let commands = [
        "socket wss://example.com/api/be",
        "fetch https://example.com/",
        "file notes kept here",
        "sleep 1",
    ];
    let (sleeping, keeping) = pump.run(async move {
        let granted = |grant| {
            guest::sandbox::Instance::new(
                capabilities_app(),
                Config {
                    grants: vec![grant],
                    ..app_config()
                },
            )
        };
        let sleeping = granted(api::Grant::Timers);
        let keeping = granted(api::Grant::Files("kept".to_owned()));
        (
            reports(&sleeping, &commands).await,
            reports(&keeping, &commands).await,
        )
    });
    let not_granted = format!("failed {}", be_wasm_host::capabilities::NOT_GRANTED);
    assert_eq!(sleeping[0], not_granted, "no network without the grant");
    assert_eq!(sleeping[1], "failed Denied");
    assert!(
        sleeping[2].starts_with("failed "),
        "no directory without the grant: {}",
        sleeping[2]
    );
    assert_eq!(sleeping[3], "slept", "what was granted is served");
    assert_eq!(
        keeping,
        [
            not_granted.as_str(),
            "failed Denied",
            "wrote kept here",
            "failed Denied"
        ],
        "an instance granted only files is refused the rest by its host, not left waiting"
    );
    let _ = std::fs::remove_dir_all(&root);
}
