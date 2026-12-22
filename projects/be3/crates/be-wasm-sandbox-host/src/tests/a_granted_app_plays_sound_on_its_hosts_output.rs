use super::*;
use be_wasm_capabilities_api::audio::Format;
use be_wasm_host::capabilities::{Audio, Output, OutputEvent, OutputEvents};

/// A host's sound output that plays what is written at once, keeping it.
#[derive(Clone, Default)]
struct Speaker(Arc<std::sync::Mutex<Vec<(Format, Vec<f32>)>>>);

struct Played {
    speaker: Speaker,
    at: usize,
    events: OutputEvents,
}

impl Audio for Speaker {
    fn open(&self, format: Format, mut events: OutputEvents) -> Box<dyn Output> {
        events(OutputEvent::Opened(Ok(())));
        let mut streams = self.0.lock().unwrap();
        streams.push((format, Vec::new()));
        Box::new(Played {
            speaker: self.clone(),
            at: streams.len() - 1,
            events,
        })
    }
}

impl Output for Played {
    fn write(&mut self, samples: Vec<f32>, room: Box<dyn FnOnce(Result<(), String>) + Send>) {
        self.speaker.0.lock().unwrap()[self.at].1.extend(samples);
        room(Ok(()));
        (self.events)(OutputEvent::Drained);
    }

    fn pause(&mut self, _: bool) {}

    fn clear(&mut self) {}

    fn played(&self) -> u64 {
        self.speaker.0.lock().unwrap()[self.at].1.len() as u64
    }
}

/// An app the root grants sound plays PCM it made on its host's output, answered at its own end
/// as the network is; on a host with no output its stream says it cannot open.
#[test]
fn a_granted_app_plays_sound_on_its_hosts_output() {
    let speaker = Speaker::default();
    let mut pump = Pump::holding(Holds {
        audio: Some(Arc::new(speaker.clone())),
        ..holds()
    });
    let played = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities(),
            Config {
                grants: vec![api::Grant::Audio],
                ..app_config()
            },
        );
        instance.started().await.unwrap().expect("the guest starts");
        reports(&instance, &["play 800"]).await
    });
    assert_eq!(played, ["played 800"]);
    let streams = speaker.0.lock().unwrap().clone();
    assert_eq!(streams.len(), 1, "one stream was opened");
    assert_eq!(
        streams[0].0,
        Format {
            rate: 8000,
            channels: 1
        }
    );
    let expected: Vec<f32> = (0..800).map(|at| at as f32 / 800.0).collect();
    assert_eq!(
        streams[0].1, expected,
        "the host was handed the frames as made"
    );

    let mut silent = Pump::holding(Holds {
        audio: Some(Arc::new(be_wasm_host::capabilities::NoOutput)),
        ..holds()
    });
    let refused = silent.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities(),
            Config {
                grants: vec![api::Grant::Audio],
                ..app_config()
            },
        );
        instance
            .started()
            .await
            .unwrap()
            .expect("an app granted sound starts where there is no output");
        reports(&instance, &["play 800"]).await
    });
    assert_eq!(
        refused,
        [format!("failed {}", be_wasm_host::capabilities::NO_OUTPUT)],
        "its stream says it cannot open"
    );
}
