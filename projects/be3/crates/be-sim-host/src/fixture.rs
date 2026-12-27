//! One app stepped alone through what it was given once, for a test that begins with a person's
//! report (projects/be3/guides/running/replay.md, As a test). Unlike a replay it holds the app to
//! nothing: a build that does something else goes on, so the test says whether it does right.

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use be_wasm_host::{
    App, Host,
    tape::{self, Answer, Call, Called, Loading, Recorder, Tape},
};
use be_wasm_ops::{Carried, FrameHead, MethodId, OpId, OpKind};

/// What one app was given, a step at a time from its start.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct Fixture {
    pub app: String,
    pub memory_limit: Option<usize>,
    pub steps: Vec<Given>,
}

/// What a step was given.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct Given {
    pub frames: Vec<GivenFrame>,
    /// Each reading of a clock: which, and what it said.
    pub clocks: Vec<(u64, u64)>,
    /// The random bytes it drew, in hex.
    pub random: Vec<String>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct GivenFrame {
    /// What it is, for whoever reads the file.
    pub is: String,
    /// The call of the app's it answers: its method, and how many of that method came before. The
    /// app numbers its calls by all it makes, which another build may do otherwise.
    pub answers: Option<(MethodId, usize)>,
    /// In hex.
    pub frame: String,
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn bytes(hex: &str) -> Result<Vec<u8>, String> {
    let digits = hex.as_bytes().chunks(2);
    let bytes = digits.map(|pair| {
        let pair = std::str::from_utf8(pair).ok()?;
        u8::from_str_radix(pair, 16)
            .ok()
            .filter(|_| pair.len() == 2)
    });
    let bytes: Option<Vec<u8>> = bytes.collect();
    bytes.ok_or_else(|| "the fixture has bytes that are not in hex".to_owned())
}

/// The calls an app made, each by its method and how many of that came before.
#[derive(Default)]
pub struct Made {
    counts: HashMap<MethodId, usize>,
    calls: HashMap<OpId, (MethodId, usize)>,
}

impl Made {
    pub fn sent(&mut self, frame: &[u8]) {
        if let Ok(FrameHead::Start { op, method, .. }) = FrameHead::of(frame) {
            let count = self.counts.entry(method).or_default();
            self.calls.insert(op, (method, *count));
            *count += 1;
        }
    }

    pub fn call(&self, op: OpId) -> Option<(MethodId, usize)> {
        self.calls.get(&op).copied()
    }

    fn op(&self, call: (MethodId, usize)) -> Option<OpId> {
        let mut calls = self.calls.iter();
        calls.find(|(_, made)| **made == call).map(|(op, _)| *op)
    }
}

/// An app that was given all of a fixture.
pub struct Ran {
    app: App,
    /// Why it stopped, if it did.
    pub failure: Option<String>,
    /// How many answers it was not given, as it had not made their calls.
    pub unasked: usize,
}

impl Fixture {
    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|why| format!("this is no fixture: {why}"))
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a fixture is plain data")
    }

    /// Gives all of it to the app `load` loads, on a gpu that draws nothing.
    pub fn run(&self, load: impl FnOnce(&Host) -> Result<App, String>) -> Result<Ran, String> {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let outside = Outside::default();
        let recorder: Arc<dyn Recorder> = Arc::new(outside.clone());
        let mut host = Host::new(device, queue)?.with_recorder(Some(recorder.into()));
        if let Some(limit) = self.memory_limit {
            host = host.with_memory_limit(limit);
        }
        let mut steps = self.steps.iter();
        outside.reads(steps.next().ok_or("the fixture has no steps")?)?;
        let mut app = load(&host)?;
        let (mut made, mut unasked) = (Made::default(), 0);
        let mut failure = app.start().err();
        for given in steps {
            if failure.is_some() {
                break;
            }
            for frame in app.take_outbound() {
                made.sent(&frame);
            }
            let mut frames = Vec::new();
            for frame in &given.frames {
                let bytes = bytes(&frame.frame)?;
                match frame.answers {
                    None => frames.push(bytes),
                    Some(call) => match made.op(call) {
                        Some(op) => frames.push(answer(op, &bytes)?),
                        None => unasked += 1,
                    },
                }
            }
            outside.reads(given)?;
            app.deliver(frames);
            failure = app.step().err();
        }
        Ok(Ran {
            app,
            failure,
            unasked,
        })
    }
}

/// `frame`, an answer to a call, as one to `op`.
fn answer(op: OpId, frame: &[u8]) -> Result<Vec<u8>, String> {
    let (head, carried) = FrameHead::split(frame).map_err(|why| why.to_string())?;
    let head = match head {
        FrameHead::Yield { .. } => FrameHead::Yield { op },
        FrameHead::Complete { error, .. } => FrameHead::Complete { op, error },
        FrameHead::Credit { items, bytes, .. } => FrameHead::Credit { op, items, bytes },
        FrameHead::Start { .. } | FrameHead::Cancel { .. } => {
            return Err("the fixture answers a call with no answer".to_owned());
        }
    };
    Ok(head.frame(&Carried::encoded(carried.to_vec())))
}

/// The op the app is asked by, which no host came to.
const ASKED: OpId = 1 << 62;

impl Ran {
    /// The frames its last step sent.
    pub fn take_sent(&mut self) -> Vec<Vec<u8>> {
        self.app.take_outbound()
    }

    /// What it answers `method`, one of its own that takes no arguments, such as its paintings.
    pub fn ask(&mut self, method: MethodId) -> Result<Vec<u8>, String> {
        let head = FrameHead::Start {
            op: ASKED,
            parent: None,
            method,
            kind: OpKind::Awaited,
        };
        self.app.take_outbound();
        self.app.deliver(vec![head.frame(&Carried::default())]);
        self.app.step()?;
        for frame in self.app.take_outbound() {
            if let Ok((FrameHead::Complete { op: ASKED, error }, answer)) = FrameHead::split(&frame)
            {
                return match error {
                    Some(error) => Err(format!("it did not answer: {error:?}")),
                    None => Ok(answer.to_vec()),
                };
            }
        }
        Err("it did not answer in one step".to_owned())
    }
}

/// The clocks and the randomness of a step, as the fixture has them.
#[derive(Clone, Default)]
struct Outside(Arc<Mutex<Read>>);

#[derive(Default)]
struct Read {
    clocks: VecDeque<(u64, u64)>,
    random: VecDeque<Vec<u8>>,
    /// What each clock last said, for a reading more than the recorded app made.
    said: BTreeMap<u64, u64>,
    /// How often it drew bytes the recorded app had not.
    drawn: u64,
}

impl Outside {
    fn read(&self) -> MutexGuard<'_, Read> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn reads(&self, given: &Given) -> Result<(), String> {
        let random: Result<_, _> = given.random.iter().map(|drawn| bytes(drawn)).collect();
        let mut read = self.read();
        read.clocks = given.clocks.iter().copied().collect();
        read.random = random?;
        Ok(())
    }
}

impl Read {
    fn clock(&mut self, clock: u64) -> u64 {
        if let Some(next) = self.clocks.iter().position(|(which, _)| *which == clock)
            && let Some((_, said)) = self.clocks.remove(next)
        {
            self.said.insert(clock, said);
        }
        self.said.get(&clock).copied().unwrap_or_default()
    }

    fn random(&mut self, length: usize) -> Vec<u8> {
        if self.random.front().is_some_and(|next| next.len() == length) {
            return self.random.pop_front().unwrap_or_default();
        }
        // Others than any before, and the same every run.
        self.drawn += 1;
        let mut seed = [0; 32];
        seed[..8].copy_from_slice(&self.drawn.to_le_bytes());
        let mut stream = be_wasm_pure_wasi::Keystream::new(seed);
        let mut bytes = vec![0; length];
        stream.fill(&mut bytes);
        bytes
    }
}

impl Recorder for Outside {
    fn tape(&self, _: Loading<'_>) -> Option<Box<dyn Tape>> {
        Some(Box::new(self.clone()))
    }
}

impl Tape for Outside {
    fn delivered(&mut self, _: &[Vec<u8>]) {}

    fn began(&mut self, _: Call) {}

    fn called(&mut self, called: &Called<'_>) -> Option<Answer<'static>> {
        let argument = called.arguments.first().copied().unwrap_or_default();
        match called.import {
            tape::CLOCK => Some(Answer::Number(self.read().clock(argument))),
            tape::RANDOM => Some(Answer::Written {
                head: self.read().random(argument as usize).into(),
                lists: Vec::new().into(),
            }),
            tape::WAIT => Some(Answer::Nothing),
            _ => None,
        }
    }

    fn answered(&mut self, _: Answer<'_>) {}

    fn sent(&mut self, _: &[u8]) {}

    fn ended(&mut self, _: bool, _: Option<&str>) {}
}
