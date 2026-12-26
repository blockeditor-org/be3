use super::*;

/// One instance asks what another serves it, which neither sends their spawner: its host, which
/// does not wait for them to be done (`Server::hear_out`), is woken for the one frame the first
/// then reports, and not as either takes in what crossed.
#[test]
fn what_crosses_between_two_instances_wakes_no_one_who_waits_for_neither() {
    let mut pump = Pump::new();
    let (holder, server) = pump.run(async {
        let [holder, server] = ["holder", "server"].map(|name| {
            let config = Config {
                name: name.to_owned(),
                ..app_config()
            };
            guest::Instance::new(capabilities(), config)
        });
        let grant = api::Grant::Sibling(api::SiblingGrant {
            name: "shelf".to_owned(),
            server: server.op(),
        });
        holder.grant(grant).await.unwrap().unwrap();
        let told = be_wasm_capabilities_testing::command("serve shelf");
        server.send(vec![told]);
        for instance in [&holder, &server] {
            instance.started().await.unwrap().unwrap();
            instance.settled().await.unwrap();
        }
        (holder, server)
    });
    pump.server.hear_out(false);
    // Takes in that no one waits for them now, and every wake until then.
    pump.turn();
    while pump.woken.try_recv().is_ok() {}

    let asked = be_wasm_capabilities_testing::command("cover shelf Emma");
    pump.executor.enter(|| holder.send(vec![asked]));
    pump.turn();
    pump.wait();
    let (holder, heard) = pump.run(async move {
        let heard = holder.next().await.unwrap().expect("the guest runs");
        (holder, heard)
    });
    assert_eq!(heard, [b"covers Emma".to_vec()]);
    // Their threads end only once the last wake was called.
    pump.executor.enter(|| drop((holder, server)));
    pump.turn();
    be_wasm_guest_host::thread::wait_for_workers(Duration::from_secs(10));
    assert_eq!(pump.woken.try_iter().count(), 0, "one wake, for the report");
}
