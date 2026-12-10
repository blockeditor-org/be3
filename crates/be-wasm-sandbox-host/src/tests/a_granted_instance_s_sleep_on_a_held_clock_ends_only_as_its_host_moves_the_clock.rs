use super::*;

/// The host holds the clock a granted instance sleeps on, as be-host does while drive's clock
/// is stopped: the instance reads it as its monotonic clock, its sleep waits however long passes,
/// the host reads when the sleep falls due, and only holding the clock there wakes it.
#[test]
fn a_granted_instance_s_sleep_on_a_held_clock_ends_only_as_its_host_moves_the_clock() {
    let root = files_root("held-clock");
    let mut pump = Pump::granting(Capabilities {
        files: Some(root.clone()),
        ..Capabilities::default()
    });
    // An instant on the monotonic clock, read from nothing that moves.
    let start = be_wasm_host::Clock::origin() + Duration::from_secs(1);
    pump.server.hold_clock(Some(start));
    let instance = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Timers, api::Grant::Files("held".to_owned())],
                ..app_config()
            },
        );
        instance.started().await.unwrap().expect("the guest starts");
        // The file's report comes in the step the sleep began in, or after it, so once it
        // arrives the host holds the sleep.
        let commands = ["sleep 50", "file ready here"];
        instance
            .send(commands.map(be_wasm_capabilities_testing::command).to_vec())
            .await
            .unwrap();
        let frames = instance.next().await.unwrap().expect("the guest runs");
        assert_eq!(
            frames,
            [b"wrote here".to_vec()],
            "only the file's report comes while the clock is held"
        );
        instance
    });
    let due = start + Duration::from_millis(50);
    assert_eq!(
        pump.server.pending_sleeps(),
        [due],
        "the host reads when the sleep falls due on its clock"
    );

    pump.server.hold_clock(Some(due - Duration::from_nanos(1)));
    assert_eq!(
        pump.server.pending_sleeps(),
        [due],
        "the sleep waits while the clock is short of it"
    );
    pump.server.hold_clock(Some(due));
    let frames = pump.run(async move { instance.next().await.unwrap().expect("the guest runs") });
    assert_eq!(
        frames,
        [b"slept".to_vec()],
        "the sleep ends once the clock is held at its time, which the guest reads"
    );
    assert_eq!(pump.server.pending_sleeps(), []);
    let _ = std::fs::remove_dir_all(&root);
}
