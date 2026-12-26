//! The page's half of an instance's sound on the web (`be3:capabilities`' `audio`): a worker
//! cannot reach Web Audio, so the page opens a node of one `AudioContext` for each stream the
//! capabilities shim (be-wasm-capabilities-shim) opens, and hands the stream's channel to the
//! node's processor, which the worker then feeds directly. The processor converts the stream's
//! rate and channels to the context's, as rodio does natively, and tells the worker how much it
//! played and how much waits, which answers its writes (`audio::LEAD`).

use wasm_bindgen::{JsCast, prelude::*};

#[wasm_bindgen(inline_js = r#"
// The AudioWorklet processor of one stream: interleaved f32 PCM at the stream's rate and
// channels, queued as the worker writes it, read out at the context's rate by linear
// interpolation, each output channel the stream's own of that number, a mono stream's one, or
// silence.
const PROCESSOR = `
class Be3Stream extends AudioWorkletProcessor {
    constructor(options) {
        super();
        const { rate, channels } = options.processorOptions;
        this.channels = channels;
        this.step = rate / sampleRate;
        this.chunks = [];
        this.head = 0;
        this.fraction = 0;
        this.queued = 0;
        this.played = 0;
        this.seq = 0;
        this.paused = false;
        this.closed = false;
        this.pending = false;
        this.quanta = 0;
        this.stream = null;
        this.port.onmessage = (event) => {
            const data = event.data;
            if (data.stream) {
                this.stream = data.stream;
                this.stream.onmessage = (message) => this.receive(message.data);
                this.stream.postMessage({ kind: "opened" });
            } else if (data.kind === "close") {
                this.closed = true;
            }
        };
    }

    receive(data) {
        if (data.kind === "write") {
            this.chunks.push(data.samples);
            this.queued += Math.floor(data.samples.length / this.channels);
            this.seq = data.seq;
            this.pending = this.queued > 0 || this.pending;
        } else if (data.kind === "pause") {
            this.paused = data.paused;
        } else if (data.kind === "clear") {
            this.chunks = [];
            this.head = 0;
            this.fraction = 0;
            this.queued = 0;
        } else if (data.kind === "close") {
            this.closed = true;
            this.stream.close();
            return;
        }
        this.report();
    }

    report() {
        this.quanta = 0;
        this.stream?.postMessage({ kind: "played", played: this.played, queued: this.queued, seq: this.seq });
    }

    // The sample of channel c of the k-th frame from the head of the queue.
    sample(k, c) {
        let index = this.head + k;
        for (const chunk of this.chunks) {
            const frames = Math.floor(chunk.length / this.channels);
            if (index < frames) return chunk[index * this.channels + c];
            index -= frames;
        }
        return 0;
    }

    advance() {
        this.head += 1;
        this.queued -= 1;
        this.played += 1;
        if (this.head >= Math.floor(this.chunks[0].length / this.channels)) {
            this.chunks.shift();
            this.head = 0;
        }
    }

    process(_, outputs) {
        if (this.closed) return false;
        const output = outputs[0];
        const length = output[0].length;
        if (this.paused || this.stream === null) return true;
        const was = this.played;
        for (let frame = 0; frame < length && this.queued > 0; frame++) {
            for (let channel = 0; channel < output.length; channel++) {
                const from = channel < this.channels ? channel : this.channels === 1 ? 0 : -1;
                if (from < 0) continue;
                const a = this.sample(0, from);
                const b = this.queued > 1 ? this.sample(1, from) : a;
                output[channel][frame] = a + (b - a) * this.fraction;
            }
            this.fraction += this.step;
            while (this.fraction >= 1 && this.queued > 0) {
                this.fraction -= 1;
                this.advance();
            }
        }
        if (this.queued === 0) this.fraction = 0;
        if (this.played !== was) {
            this.quanta += 1;
            // Every eight quanta (some 20 ms) while it plays, and as it runs dry.
            if (this.quanta >= 8 || this.queued === 0) this.report();
        }
        if (this.pending && this.queued === 0) {
            this.pending = false;
            this.stream.postMessage({ kind: "drained" });
        }
        return true;
    }
}
registerProcessor("be3-stream", Be3Stream);
`;

let loading = null;

// The page's one AudioContext, its processor added, resumed once the person first presses
// anything where the browser holds it suspended until then.
function context() {
    loading ??= (async () => {
        const made = new AudioContext();
        const url = URL.createObjectURL(new Blob([PROCESSOR], { type: "text/javascript" }));
        try {
            await made.audioWorklet.addModule(url);
        } finally {
            URL.revokeObjectURL(url);
        }
        const resume = () => {
            if (made.state === "suspended") made.resume().catch(() => {});
        };
        for (const kind of ["pointerdown", "keydown", "touchend"]) {
            addEventListener(kind, resume, { capture: true });
        }
        resume();
        return made;
    })();
    return loading;
}

// Answers the streams an instance's worker opens on `port`, until `close`d as the worker stops.
export function serve_audio(port) {
    const streams = new Map();
    // What answers the workers the port's own spawned and granted sound (`Sound::Through`).
    const below = new Map();
    port.onmessage = async (event) => {
        const data = event.data;
        if (data.kind === "open") {
            const held = { node: null, closed: false };
            streams.set(data.id, held);
            try {
                const made = await context();
                if (held.closed) {
                    data.stream.close();
                    return;
                }
                const channels = Math.max(1, Math.min(data.channels, made.destination.maxChannelCount));
                held.node = new AudioWorkletNode(made, "be3-stream", {
                    numberOfInputs: 0,
                    numberOfOutputs: 1,
                    outputChannelCount: [channels],
                    processorOptions: { rate: data.rate, channels: data.channels },
                });
                held.node.connect(made.destination);
                held.node.port.postMessage({ stream: data.stream }, [data.stream]);
            } catch (error) {
                streams.delete(data.id);
                data.stream.postMessage({ kind: "opened", error: String(error?.message ?? error) });
                data.stream.close();
            }
        } else if (data.kind === "close") {
            const held = streams.get(data.id);
            streams.delete(data.id);
            if (held) close(held);
        } else if (data.kind === "serve") {
            below.set(data.id, serve_audio(data.port));
        } else if (data.kind === "unserve") {
            below.get(data.id)?.close();
            below.delete(data.id);
        }
    };
    const close = (held) => {
        held.closed = true;
        held.node?.port.postMessage({ kind: "close" });
        held.node?.disconnect();
    };
    return {
        close() {
            for (const held of streams.values()) close(held);
            streams.clear();
            for (const served of below.values()) served.close();
            below.clear();
            port.close();
        },
    };
}
"#)]
extern "C" {
    /// Answers the streams opened on `port`; what it answers is closed with the stream's worker.
    fn serve_audio(port: &web_sys::MessagePort) -> JsValue;
}

/// How a worker granted sound reaches the page's Web Audio.
#[derive(Clone)]
pub enum Sound {
    /// Started from the page itself.
    Page,
    /// Started from a worker that reaches it through this port, which has the page answer the new
    /// worker's streams too.
    Through(web_sys::MessagePort),
}

/// What answers one worker's streams, until dropped as the worker stops.
pub(crate) enum Served {
    Here(JsValue),
    /// The page answers them, asked through this port by this number.
    Through(web_sys::MessagePort, u32),
}

impl Served {
    /// Has the streams opened on `port`, the page's end of the channel the worker is handed as its
    /// `audio` grant, answered.
    pub(crate) fn new(sound: &Sound, port: &web_sys::MessagePort) -> Self {
        thread_local! {
            static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        }
        match sound {
            Sound::Page => Self::Here(serve_audio(port)),
            Sound::Through(page) => {
                let id = NEXT.get();
                NEXT.set(id.wrapping_add(1));
                let message = super::message("serve");
                super::set(&message, "id", &id.into());
                super::set(&message, "port", port);
                let _ = page.post_message_with_transferable(&message, &js_sys::Array::of1(port));
                Self::Through(page.clone(), id)
            }
        }
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        match self {
            Self::Here(served) => {
                if let Some(close) = super::get(served, "close").dyn_ref::<js_sys::Function>() {
                    let _ = close.call0(served);
                }
            }
            Self::Through(page, id) => {
                let message = super::message("unserve");
                super::set(&message, "id", &(*id).into());
                let _ = page.post_message(&message);
            }
        }
    }
}
