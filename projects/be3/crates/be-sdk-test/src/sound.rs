//! The sound output a test's host serves its app (`be3:capabilities`' `audio`), answered by the
//! capabilities' own host (`be_wasm_capabilities_host::Serving`) as a real host answers them,
//! recording what is played. Everything written plays at once unless the test holds it.

use std::sync::{Arc, Mutex, PoisonError};

use be_wasm_capabilities_api::audio::Format;
use be_wasm_capabilities_api::host::{Audio, Output, OutputEvent, OutputEvents};

/// What the app played, and how the test has the output behave.
#[derive(Clone, Default)]
pub struct Sound(Arc<Mutex<Played>>);

#[derive(Default)]
struct Played {
    streams: Vec<Held>,
    refused: Option<String>,
    held: bool,
}

struct Held {
    recorded: Recorded,
    events: OutputEvents,
}

/// A stream the app opened, as it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorded {
    pub format: Format,
    /// Every sample written, interleaved, cleared ones among them.
    pub samples: Vec<f32>,
    /// Frames played.
    pub played: u64,
    pub paused: bool,
    /// Whether the app still holds it.
    pub open: bool,
}

impl Sound {
    fn played(&self) -> std::sync::MutexGuard<'_, Played> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The streams the app opened, in the order it opened them.
    pub fn streams(&self) -> Vec<Recorded> {
        self.played()
            .streams
            .iter()
            .map(|held| held.recorded.clone())
            .collect()
    }

    /// Has streams opened from now on fail to open, saying `why`, as a host with no output does.
    pub fn refuse(&self, why: &str) {
        self.played().refused = Some(why.to_owned());
    }

    /// While held, nothing written plays: the streams stay as if the device were slow.
    /// Letting go plays everything written.
    pub fn hold(&self, held: bool) {
        let mut played = self.played();
        played.held = held;
        if !held {
            for stream in &mut played.streams {
                finish(stream);
            }
        }
    }
}

/// Plays everything written to `stream`, unless it is paused.
fn finish(stream: &mut Held) {
    let written = (stream.recorded.samples.len()
        / usize::from(stream.recorded.format.channels.max(1))) as u64;
    if stream.recorded.open && !stream.recorded.paused && stream.recorded.played < written {
        stream.recorded.played = written;
        (stream.events)(OutputEvent::Drained);
    }
}

impl Audio for Sound {
    fn open(&self, format: Format, mut events: OutputEvents) -> Box<dyn Output> {
        let mut played = self.played();
        events(OutputEvent::Opened(match &played.refused {
            Some(why) => Err(why.clone()),
            None => Ok(()),
        }));
        played.streams.push(Held {
            recorded: Recorded {
                format,
                samples: Vec::new(),
                played: 0,
                paused: false,
                open: true,
            },
            events,
        });
        Box::new(Stream {
            sound: self.clone(),
            index: played.streams.len() - 1,
        })
    }
}

struct Stream {
    sound: Sound,
    index: usize,
}

impl Stream {
    fn with<R>(&self, act: impl FnOnce(&mut Held, bool) -> R) -> R {
        let mut played = self.sound.played();
        let held = played.held;
        act(&mut played.streams[self.index], held)
    }
}

impl Output for Stream {
    fn write(&mut self, samples: Vec<f32>, room: Box<dyn FnOnce(Result<(), String>) + Send>) {
        self.with(|stream, held| {
            stream.recorded.samples.extend(samples);
            if !held {
                finish(stream);
            }
        });
        room(Ok(()));
    }

    fn pause(&mut self, paused: bool) {
        self.with(|stream, held| {
            stream.recorded.paused = paused;
            if !held {
                finish(stream);
            }
        });
    }

    fn clear(&mut self) {}

    fn played(&self) -> u64 {
        self.with(|stream, _| stream.recorded.played)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.with(|stream, _| stream.recorded.open = false);
    }
}
