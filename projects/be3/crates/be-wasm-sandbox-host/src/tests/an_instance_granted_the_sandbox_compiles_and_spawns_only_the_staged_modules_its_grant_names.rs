use super::*;

/// What the capabilities guest, granted the sandbox for `which`, reports of spawning a type module,
/// a worker and another app, of granting the type module timers, and of running a module it compiled.
fn reported(which: api::SandboxGrant) -> Vec<String> {
    let app = be_wasm_guest_echo::APP_ID;
    let worker = be_sdk_worker_echo::ECHO.module();
    let mut pump = Pump::granting(Capabilities {
        type_modules: echo_types(),
        // The echo app's worker stands in for one of the capabilities guest's own.
        workers: Arc::new(
            [(
                be_wasm_capabilities_testing::APP_ID.to_owned(),
                echo_workers(),
            )]
            .into(),
        ),
        ..Capabilities::default()
    });
    pump.run(async move {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Sandbox(which)],
                ..app_config()
            },
        );
        let mut reports = reports(
            &instance,
            &[
                &format!("type {app}"),
                &format!("app  {worker}"),
                &format!("app {app} {ECHO_ENTRY}"),
                &format!("granting {app}"),
            ],
        )
        .await;
        reports.push(
            report(
                &instance,
                be_wasm_capabilities_testing::compile_command(ECHO),
            )
            .await,
        );
        reports
    })
}

#[test]
fn an_instance_granted_the_sandbox_compiles_and_spawns_only_the_staged_modules_its_grant_names() {
    let stack = reported(api::SandboxGrant::TypeModules);
    let app = reported(api::SandboxGrant::Workers);

    assert_eq!(stack[0], "typed hello");
    assert!(stack[1].contains("stages no worker"), "{}", stack[1]);
    assert!(app[0].contains("no type module"), "{}", app[0]);
    assert_eq!(app[1], "spawned");
    for reports in [stack, app] {
        assert_eq!(reports[2], format!("failed {OWN_WORKERS_ONLY}"));
        assert!(reports[3].starts_with("failed"), "{}", reports[3]);
        assert_eq!(reports[4], "echoed hello");
    }
}
