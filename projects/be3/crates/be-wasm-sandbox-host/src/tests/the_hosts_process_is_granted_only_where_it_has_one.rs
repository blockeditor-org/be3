use super::*;

/// A command line gives the root its process to hand to the program it runs; be-host holds none
/// for it, so no app there gets one.
#[test]
fn the_hosts_process_is_granted_only_where_it_has_one() {
    let started = |process| {
        Pump::holding(Holds { process, ..holds() }).run(async {
            let instance = guest::Instance::new(
                echo_app(),
                Config {
                    grants: vec![api::Grant::Process],
                    ..app_config()
                },
            );
            instance.started().await.unwrap()
        })
    };
    assert_eq!(started(None), Err(not_held("process")));
    assert_eq!(started(Some(Process::new(vec!["be".to_owned()]))), Ok(()));
}
