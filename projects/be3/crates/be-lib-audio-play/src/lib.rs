//! Sound an app plays (projects/be3/guides/apps/editor.md, "Holding the pointer and sound"): a
//! file decoded here, in the guest, with symphonia, and played as PCM through the `audio`
//! capability its root grants every app (`be3:capabilities`' `audio`), which the host plays on
//! the device's output. The host decodes nothing.
//!
//! A `Player` holds one file. Its status changes only when playback starts, pauses, resumes,
//! ends or fails, with where playback was then; between, whoever shows it counts on its own
//! frame clock. It asks the stream how far it played only at those moments, never each frame.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Poll, Waker};

use be_wasm_capabilities_api::audio::{Format, guest::Output};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, Decoder, DecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// How a player plays: whether it plays, where it was as this changed, how long its file lasts
/// once that is known, and why it could not play.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub playing: bool,
    pub position_micros: u64,
    pub duration_micros: Option<u64>,
    pub error: Option<String>,
}

/// About how much is decoded before it is written: a tenth of a second.
const BATCH_DIVISOR: u32 = 10;

/// One file, played from the start, paused and resumed, through a stream of its own.
#[derive(Clone)]
pub struct Player(Rc<Shared>);

struct Shared {
    state: RefCell<State>,
    changed: Box<dyn Fn(&Status)>,
}

#[derive(Default)]
struct State {
    status: Status,
    track: Option<Track>,
    stream: Option<Playing>,
    /// Counts each start, reset and load, so a playback task of an earlier one stops.
    generation: u64,
}

#[derive(Clone)]
struct Track {
    media_type: String,
    bytes: Arc<[u8]>,
}

struct Playing {
    output: Rc<Output>,
    /// Ends its playback task, which drops the stream.
    stop: Rc<Stop>,
    rate: u32,
    paused: bool,
    /// Whether everything was written and played.
    ended: bool,
}

impl Player {
    /// A player holding nothing, which calls `changed` each time its status changes.
    pub fn new(changed: impl Fn(&Status) + 'static) -> Self {
        Self(Rc::new(Shared {
            state: RefCell::default(),
            changed: Box::new(changed),
        }))
    }

    pub fn status(&self) -> Status {
        self.0.state.borrow().status.clone()
    }

    /// Holds `bytes`, a file of `media_type`, stopping what played before.
    pub fn load(&self, media_type: impl Into<String>, bytes: impl Into<Arc<[u8]>>) {
        let track = Track {
            media_type: media_type.into(),
            bytes: bytes.into(),
        };
        let duration_micros = Decoding::open(&track)
            .ok()
            .and_then(|decoding| decoding.duration);
        self.stop();
        self.change(|state| {
            state.track = Some(track);
            state.status = Status {
                duration_micros,
                ..Status::default()
            };
        });
    }

    /// Plays the file from the start, or pauses or resumes it.
    pub fn toggle(&self) {
        let held = {
            let state = self.0.state.borrow();
            state
                .stream
                .as_ref()
                .filter(|stream| !stream.ended)
                .map(|stream| (Rc::clone(&stream.output), stream.paused, stream.rate))
        };
        match held {
            Some((output, paused, rate)) => self.pause(output, !paused, rate),
            None => self.start(),
        }
    }

    /// Stops and forgets the file.
    pub fn reset(&self) {
        self.stop();
        self.change(|state| {
            state.track = None;
            state.status = Status::default();
        });
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        let status = {
            let mut state = self.0.state.borrow_mut();
            let before = state.status.clone();
            change(&mut state);
            (state.status != before).then(|| state.status.clone())
        };
        if let Some(status) = status {
            (self.0.changed)(&status);
        }
    }

    /// Lets go of the stream: its playback task ends, wherever it waits, and drops the stream,
    /// which stops it at once.
    fn stop(&self) {
        let stopped = {
            let mut state = self.0.state.borrow_mut();
            state.generation += 1;
            state.stream.take()
        };
        if let Some(stream) = stopped {
            stream.stop.fire();
        }
    }

    fn current(&self, generation: u64) -> bool {
        self.0.state.borrow().generation == generation
    }

    /// Where the stream played to, as the status counts it.
    async fn played_micros(output: &Output, rate: u32) -> Option<u64> {
        let frames = output.played().await.ok()?;
        Some(frames.saturating_mul(1_000_000) / u64::from(rate.max(1)))
    }

    fn pause(&self, output: Rc<Output>, paused: bool, rate: u32) {
        let generation = self.0.state.borrow().generation;
        if let Some(stream) = self.0.state.borrow_mut().stream.as_mut() {
            stream.paused = paused;
        }
        let player = self.clone();
        be_wasm_ops::guest::spawn(async move {
            let _ = output.pause(paused).await;
            let position = Self::played_micros(&output, rate).await;
            if !player.current(generation) {
                return;
            }
            player.change(|state| {
                state.status.playing = !paused;
                if let Some(position) = position {
                    state.status.position_micros = position;
                }
            });
        });
    }

    fn start(&self) {
        self.stop();
        let Some(track) = self.0.state.borrow().track.clone() else {
            return;
        };
        let generation = self.0.state.borrow().generation;
        let mut decoding = match Decoding::open(&track) {
            Ok(decoding) => decoding,
            Err(error) => {
                self.change(|state| state.status.error = Some(error));
                return;
            }
        };
        // The first packet says the format for certain, which some files' headers leave out.
        let first = match decoding.next_batch() {
            Ok(Some(first)) => first,
            Ok(None) => {
                self.change(|state| state.status.error = Some("The file holds no sound".into()));
                return;
            }
            Err(error) => {
                self.change(|state| state.status.error = Some(error));
                return;
            }
        };
        let format = decoding.format;
        let output = Rc::new(Output::new(format));
        let stop = Rc::new(Stop::default());
        self.0.state.borrow_mut().stream = Some(Playing {
            output: Rc::clone(&output),
            stop: Rc::clone(&stop),
            rate: format.rate,
            paused: false,
            ended: false,
        });
        let player = self.clone();
        be_wasm_ops::guest::spawn(async move {
            let played = until_stopped(&stop, player.play(&output, decoding, first, generation));
            let Some(failed) = played.await else {
                return;
            };
            if !player.current(generation) {
                return;
            }
            match failed {
                Err(error) => player.change(|state| {
                    state.stream = None;
                    state.status.playing = false;
                    state.status.error = Some(error);
                }),
                Ok(()) => {
                    let position = Self::played_micros(&output, format.rate).await;
                    if !player.current(generation) {
                        return;
                    }
                    player.change(|state| {
                        if let Some(stream) = state.stream.as_mut() {
                            stream.ended = true;
                        }
                        state.status.playing = false;
                        state.status.position_micros = state
                            .status
                            .duration_micros
                            .or(position)
                            .unwrap_or_default();
                    });
                }
            }
        });
    }

    /// Writes the whole file to `output`, from `first` on, and waits for it to play.
    async fn play(
        &self,
        output: &Output,
        mut decoding: Decoding,
        first: Vec<f32>,
        generation: u64,
    ) -> Result<(), String> {
        let called = |error: be_wasm_ops::OpError| format!("The sound output failed: {error:?}");
        output.opened().await.map_err(called)??;
        if !self.current(generation) {
            return Ok(());
        }
        self.change(|state| {
            state.status.playing = true;
            state.status.position_micros = 0;
            state.status.error = None;
        });
        let mut batch = Some(first);
        while let Some(samples) = batch {
            output.write(samples).await.map_err(called)??;
            if !self.current(generation) {
                return Ok(());
            }
            batch = decoding.next_batch()?;
        }
        output.drained().await.map_err(called)?;
        Ok(())
    }
}

/// What ends a playback task.
#[derive(Default)]
struct Stop {
    stopped: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

impl Stop {
    fn fire(&self) {
        self.stopped.set(true);
        if let Some(waker) = self.waker.borrow_mut().take() {
            waker.wake();
        }
    }
}

/// `work`'s outcome, or none once `stop` fires: `work` is dropped then, ending what it waits on.
async fn until_stopped<T>(stop: &Stop, work: impl Future<Output = T>) -> Option<T> {
    let mut work = std::pin::pin!(work);
    std::future::poll_fn(|context| {
        if stop.stopped.get() {
            return Poll::Ready(None);
        }
        if let Poll::Ready(done) = work.as_mut().poll(context) {
            return Poll::Ready(Some(done));
        }
        *stop.waker.borrow_mut() = Some(context.waker().clone());
        Poll::Pending
    })
    .await
}

/// A file being decoded.
struct Decoding {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    format: Format,
    duration: Option<u64>,
}

impl Decoding {
    fn open(track: &Track) -> Result<Self, String> {
        let source = MediaSourceStream::new(
            Box::new(std::io::Cursor::new(Arc::clone(&track.bytes))),
            Default::default(),
        );
        let mut hint = Hint::new();
        hint.mime_type(&track.media_type);
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                source,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|error| format!("The file cannot be played: {error}"))?;
        let reader = probed.format;
        let found = reader
            .tracks()
            .iter()
            .find(|track| track.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "The file holds no sound".to_owned())?;
        let params = found.codec_params.clone();
        let decoder = symphonia::default::get_codecs()
            .make(&params, &DecoderOptions::default())
            .map_err(|error| format!("The file's sound cannot be decoded: {error}"))?;
        let rate = params.sample_rate.unwrap_or(44_100);
        let duration = params
            .n_frames
            .map(|frames| frames.saturating_mul(1_000_000) / u64::from(rate.max(1)));
        Ok(Self {
            track: found.id,
            reader,
            decoder,
            format: Format {
                rate,
                channels: params
                    .channels
                    .map_or(2, |channels| channels.count() as u16),
            },
            duration,
        })
    }

    /// The next tenth of a second or so of interleaved samples, none at the file's end.
    fn next_batch(&mut self) -> Result<Option<Vec<f32>>, String> {
        let wanted =
            (self.format.rate / BATCH_DIVISOR) as usize * usize::from(self.format.channels);
        let mut batch = Vec::new();
        while batch.len() < wanted {
            let packet = match self.reader.next_packet() {
                Ok(packet) => packet,
                Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                    break;
                }
                Err(Error::ResetRequired) => break,
                Err(error) => return Err(format!("The file could not be read: {error}")),
            };
            if packet.track_id() != self.track {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                // A damaged packet is skipped, as players do.
                Err(Error::DecodeError(_)) => continue,
                Err(error) => return Err(format!("The file's sound cannot be decoded: {error}")),
            };
            let spec = *decoded.spec();
            self.format = Format {
                rate: spec.rate,
                channels: spec.channels.count() as u16,
            };
            let mut samples = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            samples.copy_interleaved_ref(decoded);
            batch.extend_from_slice(samples.samples());
        }
        Ok((!batch.is_empty()).then_some(batch))
    }
}

#[cfg(test)]
mod tests;
