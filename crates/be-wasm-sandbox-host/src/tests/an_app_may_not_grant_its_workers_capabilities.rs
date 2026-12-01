use super::*;

#[test]
fn an_app_may_not_grant_its_workers_capabilities() {
    let mut pump = Pump::echo_app();
    let started = pump.run(async {
        let worker = guest::sandbox::Instance::new(
            Source::App(StagedModule {
                app: String::new(),
                module: be_sdk_worker_echo::MODULE.to_owned(),
            }),
            Config {
                grants: vec![api::Grant::Timers],
                ..app_config()
            },
        );
        worker.started().await.unwrap()
    });
    assert_eq!(started, Err(APPS_GRANT_NOTHING.to_owned()));
}
