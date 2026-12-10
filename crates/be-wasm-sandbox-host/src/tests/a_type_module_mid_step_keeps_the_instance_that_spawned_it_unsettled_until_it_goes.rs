use super::*;

/// A type module an instance spawned through its granted sandbox is its spawner's work too: while
/// the module is mid-step the instance is not settled, though its own step ended, and once the
/// instance lets the module go, the module goes and the instance settles.
#[test]
fn a_type_module_mid_step_keeps_the_instance_that_spawned_it_unsettled_until_it_goes() {
    let mut pump = Pump::granting(Capabilities {
        type_modules: Some(Arc::new(
            // The pure echo guest stands in for a type module: a pure guest staged beside its app.
            [(
                be_wasm_guest_echo::APP_ID.to_owned(),
                Staged::new(
                    "echo-types.wasm".to_owned(),
                    Arc::new(|_| Ok(Stored::Bytes(ECHO.to_vec()))),
                ),
            )]
            .into(),
        )),
        ..Capabilities::default()
    });
    let (instance, hanging) = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Sandbox],
                ..app_config()
            },
        );
        let reports = reports(
            &instance,
            &[&format!("hang {}", be_wasm_guest_echo::APP_ID)],
        )
        .await;
        (instance, reports)
    });
    assert_eq!(hanging, ["hanging"]);
    assert_eq!(
        spawned(&pump),
        (Some("a step on the host's frames is in flight"), 1),
        "the type module's step in flight is the instance's work"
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
