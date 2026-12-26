//! The worker's half of sound on the web (`be3:capabilities`' `audio`): each stream the instance
//! opens is a channel the page hands to an AudioWorklet node of its own (be-wasm-guest-host's
//! `web::audio`), which this feeds directly. A write is answered once the processor reports less
//! than `audio::LEAD` waiting ahead of its end, as natively.

use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
};

use be_wasm_capabilities_api::{
    audio::{Format, LEAD},
    host::{Audio, Output, OutputEvent, OutputEvents},
};
use be_wasm_capabilities_host::NoOutput;
use js_sys::{Array, Float32Array, Object, Reflect};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{MessageChannel, MessageEvent, MessagePort};

type Room = Box<dyn FnOnce(Result<(), String>) + Send>;

thread_local! {
    /// The page's end of the channel the worker was handed as its `audio` grant, if it was.
    static PAGE: RefCell<Option<MessagePort>> = const { RefCell::new(None) };
    static STREAMS: RefCell<Streams> = RefCell::default();
}

#[derive(Default)]
struct Streams {
    next: u32,
    held: HashMap<u32, Stream>,
}

struct Stream {
    port: MessagePort,
    _heard: Closure<dyn FnMut(MessageEvent)>,
    events: OutputEvents,
    channels: u16,
    /// Frames a second it was opened at, for `LEAD` in frames.
    rate: u32,
    /// Why it could not open, once it heard so.
    failed: Option<String>,
    /// The last write sent, by its count.
    seq: u64,
    /// Every frame written since it opened, through each write not answered yet.
    written: u64,
    /// Each write waiting to be answered: its count, the frames written through it, and what
    /// hears it.
    rooms: VecDeque<(u64, u64, Room)>,
    /// The writes the processor has not reported taking yet: their count and frames through them.
    sent: VecDeque<(u64, u64)>,
    /// The frames written through the last write the processor reported taking.
    taken: u64,
    played: u64,
}

/// Serves the streams of a worker granted sound on `page`, the page's end of its channel, until
/// `stop`.
pub(crate) fn start(page: MessagePort) {
    PAGE.set(Some(page));
}

/// How a worker started from this one reaches the page's Web Audio: through this one's channel to
/// it, while it has one.
pub(crate) fn reach() -> Option<be_wasm_guest_host::web::Sound> {
    PAGE.with_borrow(Clone::clone)
        .map(be_wasm_guest_host::web::Sound::Through)
}

/// Lets go of every stream and of the page's channel, as the instance stopped.
pub(crate) fn stop() {
    let streams = STREAMS.take();
    for stream in streams.held.into_values() {
        let _ = stream.port.post_message(&kind("close"));
        stream.port.close();
    }
    if let Some(page) = PAGE.take() {
        page.close();
    }
}

/// The page's Web Audio, through the channel the worker was handed.
pub(crate) struct WebAudio;

impl Audio for WebAudio {
    fn open(&self, format: Format, events: OutputEvents) -> Box<dyn Output> {
        let opened = PAGE.with_borrow(|page| {
            let page = page
                .as_ref()
                .ok_or("this worker was handed no sound output")?;
            if format.channels == 0 || format.rate == 0 {
                return Err("a stream takes at least one channel at a rate above zero");
            }
            let channel = MessageChannel::new().map_err(|_| "no channel for the stream")?;
            let id = STREAMS.with_borrow_mut(|streams| {
                let id = streams.next;
                streams.next = streams.next.wrapping_add(1);
                id
            });
            let open = kind("open");
            set(&open, "id", &id.into());
            set(&open, "rate", &format.rate.into());
            set(&open, "channels", &format.channels.into());
            set(&open, "stream", &channel.port2());
            page.post_message_with_transferable(&open, &Array::of1(&channel.port2()))
                .map_err(|_| "the page could not be asked for the stream")?;
            Ok((id, channel.port1()))
        });
        let (id, port) = match opened {
            Ok(opened) => opened,
            Err(why) => {
                let mut events = Some(events);
                return NoOutput.open(
                    format,
                    Box::new(move |event| {
                        if let Some(events) = &mut events {
                            events(match event {
                                OutputEvent::Opened(Err(_)) => {
                                    OutputEvent::Opened(Err(why.to_owned()))
                                }
                                event => event,
                            });
                        }
                    }),
                );
            }
        };
        let heard = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            heard(id, &event.data());
        });
        port.set_onmessage(Some(heard.as_ref().unchecked_ref()));
        STREAMS.with_borrow_mut(|streams| {
            streams.held.insert(
                id,
                Stream {
                    port,
                    _heard: heard,
                    events,
                    channels: format.channels,
                    rate: format.rate,
                    failed: None,
                    seq: 0,
                    written: 0,
                    rooms: VecDeque::new(),
                    sent: VecDeque::new(),
                    taken: 0,
                    played: 0,
                },
            );
        });
        Box::new(WebOutput(id))
    }
}

/// What the stream `id`'s processor, or the page, said.
fn heard(id: u32, data: &JsValue) {
    let said = Reflect::get(data, &"kind".into())
        .ok()
        .and_then(|kind| kind.as_string())
        .unwrap_or_default();
    let number = |name: &str| {
        Reflect::get(data, &name.into())
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0) as u64
    };
    // What the stream's instance hears, outside the borrow of the streams.
    let mut heard: Vec<Box<dyn FnOnce()>> = Vec::new();
    STREAMS.with_borrow_mut(|streams| {
        let Some(stream) = streams.held.get_mut(&id) else {
            return;
        };
        match said.as_str() {
            "opened" => {
                let error = Reflect::get(data, &"error".into())
                    .ok()
                    .and_then(|error| error.as_string());
                let opened = match error {
                    Some(why) => {
                        stream.failed = Some(why.clone());
                        for (_, _, room) in stream.rooms.drain(..) {
                            let why = why.clone();
                            heard.push(Box::new(move || room(Err(why))));
                        }
                        Err(why)
                    }
                    None => Ok(()),
                };
                (stream.events)(OutputEvent::Opened(opened));
            }
            "played" => {
                stream.played = number("played");
                let (queued, seq) = (number("queued"), number("seq"));
                while let Some(&(sent, frames)) = stream.sent.front()
                    && sent <= seq
                {
                    stream.taken = frames;
                    stream.sent.pop_front();
                }
                // What waits ahead of a write's end: what is queued, less what the processor
                // took after it.
                let lead = LEAD.as_secs_f64() * f64::from(stream.rate);
                while let Some(&(sent, frames, _)) = stream.rooms.front()
                    && sent <= seq
                    && (queued.saturating_sub(stream.taken.saturating_sub(frames)) as f64) < lead
                {
                    let (_, _, room) = stream.rooms.pop_front().expect("a write waits");
                    heard.push(Box::new(move || room(Ok(()))));
                }
            }
            "drained" => (stream.events)(OutputEvent::Drained),
            _ => {}
        }
    });
    for heard in heard {
        heard();
    }
}

/// An open stream, by its id among the worker's.
struct WebOutput(u32);

impl WebOutput {
    fn post(&self, message: &Object, transfer: Option<&JsValue>) {
        STREAMS.with_borrow(|streams| {
            if let Some(stream) = streams.held.get(&self.0) {
                let _ = match transfer {
                    Some(transfer) => stream
                        .port
                        .post_message_with_transferable(message, &Array::of1(transfer)),
                    None => stream.port.post_message(message),
                };
            }
        });
    }
}

impl Output for WebOutput {
    fn write(&mut self, samples: Vec<f32>, room: Room) {
        let refused = STREAMS.with_borrow_mut(|streams| {
            let Some(stream) = streams.held.get_mut(&self.0) else {
                return Err("the stream is closed".to_owned());
            };
            if let Some(why) = &stream.failed {
                return Err(why.clone());
            }
            let frames = samples.len() as u64 / u64::from(stream.channels);
            stream.seq += 1;
            stream.written += frames;
            let array = Float32Array::from(samples.as_slice());
            let write = kind("write");
            set(&write, "seq", &(stream.seq as f64).into());
            set(&write, "samples", &array);
            let _ = stream
                .port
                .post_message_with_transferable(&write, &Array::of1(&array.buffer()));
            stream.sent.push_back((stream.seq, stream.written));
            Ok((stream.seq, stream.written))
        });
        match refused {
            Ok((seq, written)) => STREAMS.with_borrow_mut(|streams| {
                if let Some(stream) = streams.held.get_mut(&self.0) {
                    stream.rooms.push_back((seq, written, room));
                }
            }),
            // Answered outside the borrow of the streams, as what it wakes may write again.
            Err(why) => room(Err(why)),
        }
    }

    fn pause(&mut self, paused: bool) {
        let pause = kind("pause");
        set(&pause, "paused", &paused.into());
        self.post(&pause, None);
    }

    fn clear(&mut self) {
        self.post(&kind("clear"), None);
    }

    fn played(&self) -> u64 {
        STREAMS.with_borrow(|streams| streams.held.get(&self.0).map_or(0, |stream| stream.played))
    }
}

impl Drop for WebOutput {
    fn drop(&mut self) {
        let Some(stream) = STREAMS.with_borrow_mut(|streams| streams.held.remove(&self.0)) else {
            return;
        };
        let _ = stream.port.post_message(&kind("close"));
        stream.port.close();
        PAGE.with_borrow(|page| {
            if let Some(page) = page {
                let close = kind("close");
                set(&close, "id", &self.0.into());
                let _ = page.post_message(&close);
            }
        });
    }
}

fn kind(kind: &str) -> Object {
    let message = Object::new();
    set(&message, "kind", &kind.into());
    message
}

fn set(object: &Object, name: &str, value: &JsValue) {
    let _ = Reflect::set(object, &name.into(), value);
}
