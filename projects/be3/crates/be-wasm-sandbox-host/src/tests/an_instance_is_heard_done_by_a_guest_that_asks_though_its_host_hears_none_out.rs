use super::*;

/// A host that does not wait for the instances to be done (`Server::hear_out`) is still woken as
/// one is for the guest that waits for it: `settled` and `taken_in` are answered, though the step
/// they wait for sent nothing.
#[test]
fn an_instance_is_heard_done_by_a_guest_that_asks_though_its_host_hears_none_out() {
    let mut pump = Pump::new();
    pump.server.hear_out(false);
    pump.run(async {
        let config = Config {
            name: "worker".to_owned(),
            ..app_config()
        };
        let instance = guest::Instance::new(capabilities(), config);
        instance.started().await.unwrap().unwrap();
        for _ in 0..3 {
            // Serving an interface no one calls sends nothing.
            instance.send(Frames(vec![be_wasm_capabilities_testing::command(
                "serve shelf",
            )]));
            instance.taken_in().await.unwrap();
            instance.settled().await.unwrap();
        }
    });
}
