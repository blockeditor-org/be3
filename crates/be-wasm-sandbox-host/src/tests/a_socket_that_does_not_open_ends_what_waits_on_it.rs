use super::*;

#[test]
fn a_socket_that_does_not_open_ends_what_waits_on_it() {
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        files: None,
        ..Capabilities::default()
    });
    let reports = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Net],
                ..app_config()
            },
        );
        reports(
            &instance,
            &[
                "listen wss://unreachable.example.com/",
                "socket wss://unreachable.example.com/",
            ],
        )
        .await
    });
    assert_eq!(
        reports,
        [
            "failed wss://unreachable.example.com/ is unreachable",
            "failed wss://unreachable.example.com/ is unreachable",
        ],
        "a next waiting on a socket that did not open hears why, as whether it opened does"
    );
}
