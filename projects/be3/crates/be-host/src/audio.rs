//! The device's sound output (be-lib-audio-output) as the host serves it to the apps its root
//! grants `audio` (`be3:capabilities`): PCM the apps decoded themselves (be-lib-audio-play).

use std::sync::{Arc, Mutex, PoisonError};

use be_lib_audio_output::{Format, Stream};
use be_wasm_capabilities_api::audio::{self, LEAD};
use be_wasm_capabilities_api::host::{Audio, Output, OutputEvent, OutputEvents};

pub(crate) struct Device;

impl Audio for Device {
    fn open(&self, format: audio::Format, events: OutputEvents) -> Box<dyn Output> {
        let events = Arc::new(Mutex::new(events));
        let send = move |event| (events.lock().unwrap_or_else(PoisonError::into_inner))(event);
        let format = Format {
            rate: format.rate,
            channels: format.channels,
        };
        let stream = Stream::open(format, LEAD, {
            let send = send.clone();
            move || send(OutputEvent::Drained)
        });
        send(OutputEvent::Opened(
            stream.as_ref().map(|_| ()).map_err(Clone::clone),
        ));
        Box::new(Opened(stream))
    }
}

/// A stream as its instance holds it, or why it did not open.
struct Opened(Result<Stream, String>);

impl Output for Opened {
    fn write(&mut self, samples: Vec<f32>, room: Box<dyn FnOnce(Result<(), String>) + Send>) {
        match &self.0 {
            Ok(stream) => stream.write(&samples, || room(Ok(()))),
            Err(error) => room(Err(error.clone())),
        }
    }

    fn pause(&mut self, paused: bool) {
        if let Ok(stream) = &self.0 {
            stream.pause(paused);
        }
    }

    fn clear(&mut self) {
        if let Ok(stream) = &self.0 {
            stream.clear();
        }
    }

    fn played(&self) -> u64 {
        self.0.as_ref().map_or(0, Stream::played)
    }
}

#[cfg(test)]
mod tests;
