use super::*;

/// A request its instance drops while it waits is cancelled on the host: what `Net::fetch`
/// handed back is dropped, which natively aborts the request and in the browser its
/// `AbortController`. So is one it drops in the step that started it, whose cancel follows its
/// start to the host rather than its spawner.
#[test]
fn a_request_its_instance_drops_is_cancelled_on_the_host() {
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        ..Capabilities::default()
    });
    let held = format!("https://{SILENT}.example.com/held");
    let at_once = format!("https://{SILENT}.example.com/at-once");
    let reported = pump.run({
        let (held, at_once) = (held.clone(), at_once.clone());
        async move {
            let instance = guest::sandbox::Instance::new(
                capabilities_app(),
                Config {
                    grants: vec![api::Grant::Net],
                    ..app_config()
                },
            );
            let fetching = reports(&instance, &[&format!("hold-fetch {held}")]).await;
            let waited = !dropped(&held);
            let rest = reports(&instance, &["let-go", &format!("drop-fetch {at_once}")]).await;
            (fetching, waited, rest)
        }
    });
    assert_eq!(reported.0, ["fetching"]);
    assert!(reported.1, "the request waited while its instance held it");
    assert_eq!(reported.2, ["let go", "dropped"]);
    assert!(dropped(&held), "the request let go of was cancelled");
    assert!(
        dropped(&at_once),
        "the request dropped as it started was cancelled"
    );
}
