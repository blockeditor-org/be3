use super::*;

/// A type module an instance spawned through its granted sandbox is its spawner's work too: while
/// the module is mid-step the instance is not settled, though its own step ended and it answers `settled`, and once the
/// instance lets the module go, the module goes and the instance settles.
#[test]
fn a_type_module_mid_step_keeps_the_instance_that_spawned_it_unsettled_until_it_goes() {
    let mut pump = Pump::new();
    let (instance, hanging) = pump.run(async {
        let instance = guest::Instance::new(
            capabilities(),
            Config {
                grants: vec![api::Grant::Sandbox(api::SandboxGrant {
                    modules: vec![api::NamedModule {
                        name: "types".to_owned(),
                        module: Module::Named(checks::PURE.to_owned()),
                    }],
                    instances: 1,
                    memory: 16 << 20,
                })],
                ..app_config()
            },
        );
        let reports = reports(&instance, &["hang types"]).await;
        (instance, reports)
    });
    assert_eq!(hanging, ["hanging"]);
    assert_eq!(
        spawned(&pump),
        (Some("a step on the host's frames is in flight"), 1),
        "the type module's step in flight is the instance's work"
    );

    // Whoever only waits for the instance to take what it was sent does not wait for the module,
    // which may run for long.
    let instance = pump.run(async move {
        instance.settled().await.expect("the sandbox answers");
        instance
    });
    assert!(
        spawned(&pump).0.is_some(),
        "the instance answered before the type module was done"
    );

    // Returned, so the guest still holds the instance as it is looked at.
    let (_instance, let_go) = pump.run(async move {
        let reports = reports(&instance, &["let-go"]).await;
        (instance, reports)
    });
    assert_eq!(let_go, ["let go"]);
    assert_eq!(
        spawned(&pump).1,
        0,
        "the type module went with the instance's hold on it"
    );
    // The instance steps once more, to take the answer to its letting go.
    pump.until(|pump| spawned(pump).0.is_none());
}

/// Why the instance the guest spawned is not settled, and what its granted sandbox holds.
fn spawned(pump: &Pump) -> (Option<&'static str>, usize) {
    let served = pump
        .server
        .instances
        .values()
        .next()
        .expect("the guest spawned one");
    let spawned = served.instance.as_ref().expect("it runs");
    (spawned.unsettled(), spawned.granted_holds())
}
