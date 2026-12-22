use super::*;

/// Every staged app's WASI clocks read its host's clock, held or not, though it may not sleep on
/// it.
#[test]
fn an_app_granted_no_timers_reads_its_hosts_clock() {
    let mut pump = Pump::granting(Capabilities::default());
    let start = be_wasm_host::Clock::origin() + Duration::from_secs(1);
    pump.server.hold_clock(Some(start));
    let (instance, read) = pump.run(async {
        let instance = guest::sandbox::Instance::new(capabilities_app(), app_config());
        instance.started().await.unwrap().expect("the guest starts");
        let read = reports(&instance, &["now"]).await;
        (instance, read)
    });
    assert_eq!(read, ["now 1000000000"]);
    pump.server
        .hold_clock(Some(start + Duration::from_millis(50)));
    let read = pump.run(async move { reports(&instance, &["now"]).await });
    assert_eq!(read, ["now 1050000000"], "as its host moves it");
}
