use std::sync::Mutex;

use be_wasm_host::tape::{Loading, Recorder, Tape};

use super::*;

/// Hears nobody, and notes who would be heard.
#[derive(Default)]
struct Asked(Mutex<Vec<String>>);

impl Recorder for Asked {
    fn tape(&self, loading: Loading<'_>) -> Option<Box<dyn Tape>> {
        self.0.lock().unwrap().push(loading.name.to_owned());
        None
    }
}

/// One an app spawns, granted nothing, is its worker: the app hands it what it fetched, whether
/// the app itself is recorded or, granted the network, is not.
#[test]
fn only_what_the_root_spawns_is_recorded() {
    let asked = Arc::new(Asked::default());
    let mut pump = Pump::holding(Holds {
        host: Host {
            recorder: Some((Arc::clone(&asked) as Arc<dyn Recorder>).into()),
            ..holds().host
        },
        ..networked()
    });
    let _spawned = pump.run(async move {
        for granted in [None, Some(api::Grant::Net)] {
            let instance = spawner(granted);
            let below = reports(&instance, &["below sleep 0"]).await;
            let refused = "failed this guest holds no sleep to grant";
            assert_eq!(below, [refused], "it runs, granted no timers");
        }
    });
    assert_eq!(*asked.0.lock().unwrap(), [app_config().name]);
}
