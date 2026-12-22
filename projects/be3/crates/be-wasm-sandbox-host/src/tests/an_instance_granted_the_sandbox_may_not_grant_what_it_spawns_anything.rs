use super::*;

#[test]
fn an_instance_granted_the_sandbox_may_not_grant_what_it_spawns_anything() {
    let mut pump = Pump::echo_app();
    let started = pump.run(async {
        let worker = guest::sandbox::Instance::new(
            echo_worker(),
            Config {
                grants: vec![api::Grant::Timers],
                ..app_config()
            },
        );
        worker.started().await.unwrap()
    });
    assert_eq!(started, Err(GRANTS_NOTHING.to_owned()));
}
