use be_wasm_host::capabilities::Interface;

use super::*;

/// Sound and a platform extension taken back from an instance are taken back from the one it
/// spawned with them.
#[test]
fn a_grant_taken_back_is_taken_from_the_instances_below_too() {
    const EXTENSION: &str = "be3:desktop";
    let extension = || {
        api::Grant::Extension(api::ExtensionGrant {
            name: EXTENSION.to_owned(),
            shell: false,
        })
    };
    let (revoked, heard) = mpsc::channel();
    let revoked = std::sync::Mutex::new(revoked);
    let platform: Platform = Arc::new(move |_, instance, _| {
        let revoked = revoked.lock().unwrap().clone();
        Some(Arc::new(move |_| {
            Box::new(Offered {
                instance,
                revoked: revoked.clone(),
            }) as Box<dyn Interface>
        }))
    });
    let mut pump = Pump::holding(Holds {
        host: Host {
            platform,
            ..holds().host
        },
        audio: Some(Arc::new(be_wasm_host::capabilities::NoOutput)),
        ..holds()
    });
    let no_output = format!("failed {}", be_wasm_host::capabilities::NO_OUTPUT);
    let refused = format!("failed {}", be_wasm_host::capabilities::NOT_GRANTED);
    let _spawned = pump.run(async move {
        let play = "below audio play 8";
        let instance = spawner(Some(api::Grant::Audio));
        assert_eq!(reports(&instance, &[play]).await, [no_output]);
        instance
            .revoke(api::GrantName::Audio)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reports(&instance, &[play]).await, [refused]);

        let instance = spawner(Some(extension()));
        assert_eq!(
            reports(&instance, &[&format!("below {EXTENSION} sleep 0")]).await,
            ["failed Denied"],
            "it runs, granted no timers"
        );
        instance.revoke(extension().name()).await.unwrap().unwrap();
        instance
    });
    let mut from: Vec<u64> = (0..2)
        .map(|_| {
            heard
                .recv_timeout(Duration::from_secs(60))
                .expect("both instances' interfaces are taken back")
        })
        .collect();
    from.sort_unstable();
    from.dedup();
    assert_eq!(from.len(), 2, "one from each instance");
}

/// An extension's interface that offers no call, and says which instance's it was as it is taken
/// back.
struct Offered {
    instance: u64,
    revoked: mpsc::Sender<u64>,
}

impl Interface for Offered {
    fn accepts(&self, _: &be_wasm_ops::Started) -> bool {
        false
    }

    fn serves(&self, _: OpId) -> bool {
        false
    }

    fn call(&mut self, _: be_wasm_ops::Started, _: &mut Connection) {}

    fn canceled(&mut self, _: OpId, _: &mut Connection) {}

    fn poll(&mut self, _: &mut Connection) {}

    fn unsettled(&self) -> Option<&'static str> {
        None
    }

    fn holds(&self) -> usize {
        0
    }

    fn regranted(&mut self, _: &be_wasm_host::capabilities::Regrant) {}

    fn revoked(&mut self, _: &mut Connection) -> Vec<OpId> {
        let _ = self.revoked.send(self.instance);
        Vec::new()
    }
}
