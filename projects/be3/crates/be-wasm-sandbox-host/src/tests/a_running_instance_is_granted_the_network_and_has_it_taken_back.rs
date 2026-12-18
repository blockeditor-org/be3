use super::*;

/// The network granted an instance that runs is answered at its own end from then on, as one
/// granted at spawn is; taken back, a socket it waits on ends `denied` and its next request is
/// refused. Timers and files, which its WASI is given as it starts, can be neither.
#[test]
fn a_running_instance_is_granted_the_network_and_has_it_taken_back() {
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        ..Capabilities::default()
    });
    let (granted, listened, refused, stays) = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Audio],
                ..app_config()
            },
        );
        instance.started().await.unwrap().expect("the guest starts");
        instance
            .grant(api::Grant::Net)
            .await
            .unwrap()
            .expect("the root may grant the network");
        let granted = reports(&instance, &["fetch https://example.com/"]).await;

        // A socket it waits on, then the network taken back.
        instance
            .send(vec![be_wasm_capabilities_testing::command(
                "listen wss://example.com/quiet",
            )])
            .await
            .unwrap();
        instance
            .revoke(api::Grant::Net)
            .await
            .unwrap()
            .expect("the network can be taken back");
        let frames = instance.next().await.unwrap().expect("the guest runs");
        let listened: Vec<String> = frames
            .iter()
            .map(|frame| String::from_utf8_lossy(frame).into_owned())
            .collect();
        let refused = reports(&instance, &["fetch https://example.com/"]).await;
        let stays = (
            instance.grant(api::Grant::Timers).await.unwrap(),
            instance.revoke(api::Grant::Timers).await.unwrap(),
        );
        (granted, listened, refused, stays)
    });
    assert_eq!(granted, ["fetched 200 granted"]);
    assert_eq!(listened.len(), 1, "{listened:?}");
    assert!(
        listened[0].starts_with("failed") && listened[0].contains("Denied"),
        "the socket it waited on ended denied: {listened:?}"
    );
    assert_eq!(refused.len(), 1);
    assert!(
        refused[0].starts_with("failed"),
        "a request after is refused: {refused:?}"
    );
    assert!(
        stays.0.is_err() && stays.1.is_err(),
        "timers are granted as it starts, and stay: {stays:?}"
    );
}
