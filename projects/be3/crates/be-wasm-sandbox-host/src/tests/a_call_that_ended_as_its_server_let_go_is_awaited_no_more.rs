use super::*;

/// The one that serves another lets go of it with a call open: the call ended at its holder, so
/// nothing waits on it any more, though the grant is not taken back yet.
#[test]
fn a_call_that_ended_as_its_server_let_go_is_awaited_no_more() {
    let mut pump = Pump::new();
    let command = be_wasm_capabilities_testing::command;
    let (holder, server) = pump.run(async move {
        let [holder, server] = [(); 2].map(|()| guest::Instance::new(capabilities(), app_config()));
        let grant = api::Grant::Sibling(api::SiblingGrant {
            name: "shelf".to_owned(),
            server: server.op(),
        });
        holder.grant(grant).await.unwrap().unwrap();
        server.send(vec![command("serve shelf")]).await.unwrap();
        holder.send(vec![command("shelve shelf")]).await.unwrap();
        (holder, server)
    });
    pump.until(|pump| !pump.server.awaited(None).is_empty());
    let (_holder, _server) = pump.run(async move {
        assert_eq!(reports(&server, &["let-go-of shelf"]).await, ["let go"]);
        let heard = holder.next().await.unwrap().expect("the guest runs");
        assert_eq!(heard, [b"failed Denied".to_vec()]);
        (holder, server)
    });
    assert_eq!(pump.server.awaited(None), Vec::<String>::new());
}
