#![cfg(not(target_arch = "wasm32"))]

//! The device's sound output, which the host serves the apps it grants `audio`
//! (`be3:capabilities`, `host::Audio`): streams of PCM the apps decoded themselves
//! (be-lib-audio-play), played over cpal through rodio, which converts each stream's rate and
//! channels to the device's. It decodes nothing.
//!
//! Each stream is a queue its instance writes to and the device reads from (`Queue`); a thread
//! of its own holds the device's output, which cannot move between threads, for as long as the
//! host runs.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use be_wasm_capabilities_api::audio::{Format, LEAD};
use be_wasm_capabilities_api::host::{Audio, Output, OutputEvent, OutputEvents};

/// The device's output, opened the first time a stream is.
pub fn output() -> Arc<dyn Audio> {
    Arc::new(Device)
}

struct Device;

/// The mixer rodio plays every stream through, or why the device could not be opened.
fn mixer() -> &'static Result<rodio::OutputStreamHandle, String> {
    static MIXER: OnceLock<Result<rodio::OutputStreamHandle, String>> = OnceLock::new();
    MIXER.get_or_init(|| {
        let (sent, opened) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("audio output".to_owned())
            .spawn(move || match rodio::OutputStream::try_default() {
                Ok((stream, handle)) => {
                    let _ = sent.send(Ok(handle));
                    // The stream plays while it is held: for as long as the host runs.
                    let _stream = stream;
                    loop {
                        std::thread::park();
                    }
                }
                Err(error) => {
                    let _ = sent.send(Err(format!("Could not open the sound output: {error}")));
                }
            });
        match spawned {
            Ok(_) => opened
                .recv()
                .unwrap_or_else(|_| Err("The sound output's thread stopped".to_owned())),
            Err(error) => Err(format!("Could not start the sound output: {error}")),
        }
    })
}

impl Audio for Device {
    fn open(&self, format: Format, mut events: OutputEvents) -> Box<dyn Output> {
        // Nothing reads the queue before it is handed its events: the device reads it only once
        // written to, which waits for `Opened`.
        let queue = Queue::new(format, Box::new(|_| {}));
        let opened = match mixer() {
            Ok(mixer) => mixer
                .play_raw(Reading::new(Arc::clone(&queue), format))
                .map_err(|error| format!("Could not play on the sound output: {error}")),
            Err(error) => Err(error.clone()),
        };
        events(OutputEvent::Opened(opened));
        lock(&queue).events = events;
        Box::new(Stream(queue))
    }
}

/// A stream as its instance holds it. Dropping it stops it.
pub struct Stream(Arc<Mutex<Queue>>);

impl Output for Stream {
    fn write(&mut self, samples: Vec<f32>, room: Box<dyn FnOnce(Result<(), String>) + Send>) {
        let ready = lock(&self.0).write(samples, room);
        if let Some(room) = ready {
            room(Ok(()));
        }
    }

    fn pause(&mut self, paused: bool) {
        lock(&self.0).paused = paused;
    }

    fn clear(&mut self) {
        let rooms = lock(&self.0).clear();
        for room in rooms {
            room(Ok(()));
        }
    }

    fn played(&self) -> u64 {
        lock(&self.0).played
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        lock(&self.0).stopped = true;
    }
}

type Room = Box<dyn FnOnce(Result<(), String>) + Send>;

/// What a stream holds between its instance and the device.
pub struct Queue {
    channels: usize,
    /// How many frames `LEAD` is at the stream's rate.
    lead: u64,
    samples: VecDeque<f32>,
    /// Frames written since it opened, and frames the device took of them.
    written: u64,
    taken: u64,
    /// Frames the device played since it opened: those it took, and the silence of none.
    played: u64,
    paused: bool,
    stopped: bool,
    /// Whether something was written since it last drained.
    owed: bool,
    /// Writes waiting for room, by the frame each starts at.
    waiting: Vec<(u64, Room)>,
    events: OutputEvents,
}

fn lock(queue: &Mutex<Queue>) -> std::sync::MutexGuard<'_, Queue> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Queue {
    pub fn new(format: Format, events: OutputEvents) -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self {
            channels: usize::from(format.channels.max(1)),
            lead: (u64::from(format.rate) * LEAD.as_millis() as u64) / 1000,
            samples: VecDeque::new(),
            written: 0,
            taken: 0,
            played: 0,
            paused: false,
            stopped: false,
            owed: false,
            waiting: Vec::new(),
            events,
        }))
    }

    /// Queues `samples`, answering `room` now (handed back) when less than `lead` waits ahead.
    fn write(&mut self, samples: Vec<f32>, room: Room) -> Option<Room> {
        let start = self.written;
        let whole = samples.len() - samples.len() % self.channels;
        self.samples.extend(&samples[..whole]);
        self.written += (whole / self.channels) as u64;
        self.owed |= whole > 0;
        match start.saturating_sub(self.taken) < self.lead {
            true => Some(room),
            false => {
                self.waiting.push((start, room));
                None
            }
        }
    }

    /// Drops what is queued, handing back the writes that waited on it.
    fn clear(&mut self) -> Vec<Room> {
        self.samples.clear();
        self.written = self.taken;
        std::mem::take(&mut self.waiting)
            .into_iter()
            .map(|(_, room)| room)
            .collect()
    }

    /// Up to `frames` frames for the device, into `into`: none while paused. Answers the writes
    /// that have room now, and says when everything written has played.
    pub fn take(&mut self, frames: usize, into: &mut Vec<f32>) -> Vec<Room> {
        into.clear();
        if self.paused {
            return Vec::new();
        }
        let samples = (frames * self.channels).min(self.samples.len());
        into.extend(self.samples.drain(..samples));
        let taken = (samples / self.channels) as u64;
        self.taken += taken;
        self.played += taken;
        if self.samples.is_empty() && std::mem::take(&mut self.owed) {
            (self.events)(OutputEvent::Drained);
        }
        let (taken, lead) = (self.taken, self.lead);
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|(start, _)| start.saturating_sub(taken) < lead);
        self.waiting = waiting;
        ready.into_iter().map(|(_, room)| room).collect()
    }
}

/// How many frames the device reads of a queue at once.
const CHUNK: usize = 256;

/// A queue as rodio reads it: its samples, then silence while it has none or is paused, until
/// its stream is dropped.
struct Reading {
    queue: Arc<Mutex<Queue>>,
    format: Format,
    chunk: Vec<f32>,
    at: usize,
}

impl Reading {
    fn new(queue: Arc<Mutex<Queue>>, format: Format) -> Self {
        Self {
            queue,
            format,
            chunk: Vec::new(),
            at: 0,
        }
    }
}

impl Iterator for Reading {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at < self.chunk.len() {
            self.at += 1;
            return Some(self.chunk[self.at - 1]);
        }
        let rooms = {
            let mut queue = lock(&self.queue);
            if queue.stopped {
                return None;
            }
            queue.take(CHUNK, &mut self.chunk)
        };
        for room in rooms {
            room(Ok(()));
        }
        if self.chunk.is_empty() {
            // Silence, a frame at a time, until something is written or it resumes.
            self.chunk
                .resize(usize::from(self.format.channels.max(1)), 0.0);
        }
        self.at = 1;
        Some(self.chunk[0])
    }
}

impl rodio::Source for Reading {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.format.channels.max(1)
    }

    fn sample_rate(&self) -> u32 {
        self.format.rate.max(1)
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests;
