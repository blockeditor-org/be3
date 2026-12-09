use super::*;

#[test]
fn an_instance_granted_the_sandbox_spawns_type_modules_and_nothing_else() {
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
    let reports = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Sandbox],
                ..app_config()
            },
        );
        reports(
            &instance,
            &[
                &format!("type {}", be_wasm_guest_echo::APP_ID),
                &format!("app {} {ECHO_ENTRY}", be_wasm_guest_echo::APP_ID),
                "compile",
                &format!("granting {}", be_wasm_guest_echo::APP_ID),
            ],
        )
        .await
    });
    assert_eq!(
        reports[0], "typed hello",
        "the type module started through the sandbox its host answers at its end"
    );
    assert_eq!(reports[1], format!("failed {TYPE_MODULES_ONLY}"));
    assert_eq!(reports[2], format!("failed {TYPE_MODULES_ONLY}"));
    assert_eq!(
        reports[3],
        format!("failed {TYPE_MODULES_ONLY}"),
        "an instance granted the sandbox may grant nothing, refused before the spawn"
    );
}
