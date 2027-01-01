#![cfg(not(target_arch = "wasm32"))]

//! The device's sound output, for any native program: streams of PCM, played over cpal through
//! rodio, which converts each stream's rate and channels to the device's. It decodes nothing.
//!
//! Each `Stream` is a queue its program writes to and the device reads from (`Queue`); a thread
//! of its own holds the device's output, which cannot move between threads, for as long as the
//! program runs.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// Interleaved PCM: `channels` samples a frame, `rate` frames a second.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Format {
    pub rate: u32,
    pub channels: u16,
}

/// The mixer rodio plays every stream through, opened the first time a stream is, or why the
/// device could not be opened.
fn mixer() -> &'static Result<rodio::OutputStreamHandle, String> {
    static MIXER: OnceLock<Result<rodio::OutputStreamHandle, String>> = OnceLock::new();
    MIXER.get_or_init(|| {
        let (sent, opened) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("audio output".to_owned())
            .spawn(move || match rodio::OutputStream::try_default() {
                Ok((stream, handle)) => {
                    let _ = sent.send(Ok(handle));
                    // The stream plays while it is held: for as long as the program runs.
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

/// An open stream to the device's output. Dropping it stops it at once.
pub struct Stream(Arc<Mutex<Queue>>);

impl Stream {
    /// Opens a stream taking `format`, or says why it can't play. A write is answered once less
    /// than `lead` waits ahead of it. `drained` hears, on the device's thread, each time
    /// everything written has played.
    pub fn open(
        format: Format,
        lead: Duration,
        drained: impl FnMut() + Send + 'static,
    ) -> Result<Self, String> {
        let queue = Queue::new(format, lead);
        mixer()
            .as_ref()
            .map_err(Clone::clone)?
            .play_raw(Reading::new(Arc::clone(&queue), format, drained))
            .map_err(|error| format!("Could not play on the sound output: {error}"))?;
        Ok(Self(queue))
    }

    /// Queues `samples`, interleaved and in -1..=1, whole frames, after what is queued. `room`
    /// hears once less than the stream's lead waits ahead of them, or they are cleared: now, or
    /// on the device's thread.
    pub fn write(&self, samples: &[f32], room: impl FnOnce() + Send + 'static) {
        let ready = lock(&self.0).write(samples, Box::new(room));
        if let Some(room) = ready {
            room();
        }
    }

    /// Pauses playback, or resumes it; what is queued stays.
    pub fn pause(&self, paused: bool) {
        lock(&self.0).paused = paused;
    }

    /// Drops what is queued and not played yet.
    pub fn clear(&self) {
        let rooms = lock(&self.0).clear();
        for room in rooms {
            room();
        }
    }

    /// How many frames it played since it opened.
    pub fn played(&self) -> u64 {
        lock(&self.0).played
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        lock(&self.0).stopped = true;
    }
}

type Room = Box<dyn FnOnce() + Send>;

/// What a stream holds between its program and the device.
struct Queue {
    channels: usize,
    /// How many frames the stream's lead is at its rate.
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
}

fn lock(queue: &Mutex<Queue>) -> std::sync::MutexGuard<'_, Queue> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Queue {
    fn new(format: Format, lead: Duration) -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self {
            channels: usize::from(format.channels.max(1)),
            lead: (u64::from(format.rate) * lead.as_millis() as u64) / 1000,
            samples: VecDeque::new(),
            written: 0,
            taken: 0,
            played: 0,
            paused: false,
            stopped: false,
            owed: false,
            waiting: Vec::new(),
        }))
    }

    /// Queues `samples`, answering `room` now (handed back) when less than `lead` waits ahead.
    fn write(&mut self, samples: &[f32], room: Room) -> Option<Room> {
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

    /// Up to `frames` frames for the device, into `into`: none while paused. Hands back
    /// the writes that have room now, and whether everything written has played, to be told once
    /// the queue is unlocked, as who hears may use the stream.
    fn take(&mut self, frames: usize, into: &mut Vec<f32>) -> (Vec<Room>, bool) {
        into.clear();
        if self.paused {
            return (Vec::new(), false);
        }
        let samples = (frames * self.channels).min(self.samples.len());
        into.extend(self.samples.drain(..samples));
        let taken = (samples / self.channels) as u64;
        self.taken += taken;
        self.played += taken;
        let drained = self.samples.is_empty() && std::mem::take(&mut self.owed);
        let (taken, lead) = (self.taken, self.lead);
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|(start, _)| start.saturating_sub(taken) < lead);
        self.waiting = waiting;
        (ready.into_iter().map(|(_, room)| room).collect(), drained)
    }
}

/// How many frames the device reads of a queue at once.
const CHUNK: usize = 256;

/// A queue as rodio reads it: its samples, then silence while it has none or is paused, until
/// its stream is dropped.
struct Reading {
    queue: Arc<Mutex<Queue>>,
    format: Format,
    drained: Box<dyn FnMut() + Send>,
    chunk: Vec<f32>,
    at: usize,
}

impl Reading {
    fn new(
        queue: Arc<Mutex<Queue>>,
        format: Format,
        drained: impl FnMut() + Send + 'static,
    ) -> Self {
        Self {
            queue,
            format,
            drained: Box::new(drained),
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
        let (rooms, drained) = {
            let mut queue = lock(&self.queue);
            if queue.stopped {
                return None;
            }
            queue.take(CHUNK, &mut self.chunk)
        };
        if drained {
            (self.drained)();
        }
        for room in rooms {
            room();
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
