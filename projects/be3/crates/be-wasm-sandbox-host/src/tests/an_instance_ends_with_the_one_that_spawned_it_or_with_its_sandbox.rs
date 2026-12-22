use super::*;

/// An instance an instance spawned stops as its spawner is dropped, and as its spawner's sandbox
/// is taken back: it stops itself, so the request it waited on is cancelled, not only the room it
/// took given back.
#[test]
fn an_instance_ends_with_the_one_that_spawned_it_or_with_its_sandbox() {
    let mut pump = Pump::holding(networked());
    let mut held = Vec::new();
    for ends in ["dropped", "revoked"] {
        let url = format!("https://{SILENT}.example.com/below-{ends}");
        let fetching = format!("below net hold-fetch {url}");
        let spawned = pump.run(async move {
            let instance = spawner(Some(api::Grant::Net));
            assert_eq!(reports(&instance, &[&fetching]).await, ["fetching"]);
            instance
        });
        assert!(!dropped(&url), "it waits while its spawner runs");
        if ends == "revoked" {
            held.push(pump.run(async move {
                let sandbox = api::Grant::Sandbox(api::SandboxGrant {
                    modules: Vec::new(),
                    instances: 0,
                    memory: 0,
                });
                let revoked = spawned.revoke(sandbox).await.unwrap();
                revoked.expect("a sandbox is taken back");
                assert_eq!(
                    reports(&spawned, &["let-go"]).await,
                    ["let go"],
                    "its spawner runs on"
                );
                spawned
            }));
        } else {
            pump.run(async move { drop(spawned) });
        }
        until_dropped(&url);
    }
}
