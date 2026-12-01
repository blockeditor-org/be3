use super::*;

#[test]
fn an_instance_is_refused_what_it_was_not_granted() {
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        files: Some(files_root("refused")),
    });
    let reports = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Timers],
                ..app_config()
            },
        );
        reports(
            &instance,
            &[
                "socket wss://example.com/api/be",
                "fetch https://example.com/",
                "file notes kept here",
                "sleep 1",
            ],
        )
        .await
    });
    assert_eq!(
        reports[0],
        format!("failed {}", be_wasm_host::capabilities::NOT_GRANTED),
        "no network without the grant"
    );
    assert_eq!(reports[1], "failed Denied");
    assert!(
        reports[2].starts_with("failed "),
        "no directory without the grant: {}",
        reports[2]
    );
    assert_eq!(reports[3], "slept", "what was granted is served");
}
