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
        server.send(Frames(vec![told]));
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

    let heard = Rc::new(RefCell::new(None));
    let hears = Rc::clone(&heard);
    pump.executor.enter(|| {
        let asked = be_wasm_capabilities_testing::command("cover shelf Emma");
        holder.send(Frames(vec![asked]));
        be_wasm_ops::guest::spawn(async move {
            let next = holder.next().await.unwrap().expect("the guest runs").0;
            *hears.borrow_mut() = Some(next);
            drop((holder, server));
        });
    });
    pump.turn();
    let mut wakes = 0;
    while heard.borrow().is_none() {
        pump.wait();
        wakes += 1;
        // Takes in what woke it, and hands it to the guest.
        pump.turn();
        pump.turn();
    }
    assert_eq!(heard.take(), Some(vec![b"covers Emma".to_vec()]));
    assert_eq!(wakes, 1, "the report's");
}
