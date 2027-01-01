use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    time::Duration,
};

use be_wasm_host::{
    App, Host, Interrupter, PresentedTexture,
    tape::{self, Answer, Call, Called, Loading, Recorder, Tape},
};
use be_wasm_ops::{MethodId, method_id};

use crate::{
    hash::Hash,
    log::{Entry, Given, Header, Reader},
    recorder::PRESENT,
};

/// A guest stepped through its recording, alone.
pub struct Replay {
    pub(crate) app: App,
    playing: Playing,
    /// What it draws on (`drawn`).
    device: Option<wgpu::Device>,
    interrupter: Interrupter,
    /// The step that began as the guest loaded, until it is run.
    started: Option<Duration>,
    /// Where it left its recording, after which it runs nothing.
    differs: Option<String>,
    /// Another of it (`aside`), once asked for, and what that is loaded from.
    aside: Option<Box<Self>>,
    header: Header,
    module: Vec<u8>,
    libraries: HashMap<String, Vec<u8>>,
}

/// How long a step the recording ends within runs, which may hang as it did: what it called and
/// sent until then is all there is to see.
const UNFINISHED: Duration = Duration::from_secs(2);
/// How long any other does, which only another module than the recorded one can hang in.
const FINISHED: Duration = Duration::from_secs(60);

/// How many presents ago what a canvas's next frame is drawn on was shown.
const AGE: MethodId = method_id("be3:gpu/host@0.1.0#age");

/// A gpu for a guest that draws as it is played again (`Replay::drawn`).
pub struct Drawn {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Whether each frame is drawn whole, as onto a new canvas, rather than only what it changes.
    pub whole: bool,
}

/// One step of a guest, as it was recorded and came out again.
#[derive(Debug, PartialEq, Eq)]
pub struct Step {
    pub call: Call,
    /// Since the guest began, and how long it took, as recorded.
    pub at: Duration,
    pub took: Duration,
    /// The frames it was given and those it sent.
    pub delivered: Vec<Vec<u8>>,
    pub sent: Vec<Vec<u8>>,
    /// The imports it called that a recording answers, in order.
    pub called: Vec<MethodId>,
    pub end: End,
}

impl Step {
    /// How many times the guest presented in it, which number its presents on (`Header::presents`).
    pub fn presents(&self) -> u64 {
        let presents = self.called.iter().filter(|called| **called == PRESENT);
        presents.count() as u64
    }
}

/// How a recorded step ended.
#[derive(Debug, PartialEq, Eq)]
pub enum End {
    Returned,
    /// The guest or its host failed, and why.
    Failed(String),
    /// It was under way as the recording ends: the host ended, or the recording was read, meanwhile.
    Unfinished,
    /// It was under way as the recording ends, and hangs.
    Hangs,
}

impl Replay {
    /// Loads the guest of `recording` from its `module` and the libraries it names. A module whose
    /// SHA-256 is not the header's is another build of the guest, whose replay holds only for as
    /// long as it calls its host alike, and which cannot go on with the memory of the recorded one,
    /// if that is what the recording begins with.
    pub fn load(
        recording: Vec<u8>,
        module: &[u8],
        library: impl Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        Self::played(recording, module, library, None)
    }

    /// As `load`, but the guest draws on `drawn`, which answers what it asks of its gpu. A step
    /// then differs only where the clocks it reads are others: another gpu is waited for otherwise.
    pub fn drawn(
        recording: Vec<u8>,
        module: &[u8],
        library: impl Fn(&str) -> Result<Vec<u8>, String>,
        drawn: Drawn,
    ) -> Result<Self, String> {
        Self::played(recording, module, library, Some(drawn))
    }

    fn played(
        recording: Vec<u8>,
        module: &[u8],
        library: impl Fn(&str) -> Result<Vec<u8>, String>,
        drawn: Option<Drawn>,
    ) -> Result<Self, String> {
        let (mut reader, header) = Reader::new(recording)?;
        let same = be_wasm_dylink::sha256(module) == header.module;
        let (started, resumes) = match reader.next()? {
            Some(Entry::Began {
                call: Call::Start,
                at,
            }) => (Some(at), None),
            Some(Entry::Memory(_)) if !same => {
                return Err(
                    "the recording begins with its guest's memory, which no other module can go on \
                     with"
                        .to_owned(),
                );
            }
            Some(Entry::Memory(_)) if drawn.is_some() => {
                return Err(
                    "the recording begins with its guest's memory, and what that had on its gpu by \
                     then is in none, so what it draws cannot be checked"
                        .to_owned(),
                );
            }
            Some(Entry::Memory(memory)) => (None, Some(memory.into_owned())),
            _ => return Err("the recording does not begin with its guest".to_owned()),
        };
        let playing = Playing(Arc::new(Mutex::new(Reading {
            reader,
            next: None,
            passing: 0,
            hash: Hash::default(),
            called: Vec::new(),
            ended: None,
            // What it does as it is linked again is in no recording that begins later.
            alone: resumes.is_some(),
            resumes,
            same,
            last: HashMap::new(),
            delivered: Vec::new(),
            drawn_whole: drawn.as_ref().map(|drawn| drawn.whole),
        })));
        let device = drawn.as_ref().map(|drawn| drawn.device.clone());
        let host = match drawn {
            Some(Drawn { device, queue, .. }) => Host::new(device, queue)?,
            None => Host::on_demand(|| Err("a replay has no gpu".to_owned()))?,
        };
        let mut host = host.with_recorder(Some(
            (Arc::new(playing.clone()) as Arc<dyn Recorder>).into(),
        ));
        if let Some(limit) = header.memory_limit {
            host = host.with_memory_limit(limit);
        }
        let interrupter = host.interrupter();
        let libraries = RefCell::new(HashMap::new());
        let loaded = host.load_bytes_with_libraries(module, |identity| {
            let found = library(identity)?;
            let mut libraries = libraries.borrow_mut();
            libraries.insert(identity.to_owned(), found.clone());
            Ok(found)
        });
        let app = loaded.map_err(|why| match playing.reading().ended.take() {
            Some(Ended::Differs(differs)) => differs,
            _ => why,
        })?;
        if started.is_none() {
            playing.reading().alone = false;
        }
        Ok(Self {
            app,
            playing,
            device,
            interrupter,
            started,
            differs: None,
            aside: None,
            header,
            module: module.to_vec(),
            libraries: libraries.into_inner(),
        })
    }

    /// Another of the guest as it stands between two steps, to `ask` while this one plays on.
    pub fn aside(&mut self) -> Result<&mut Self, String> {
        let memory = self.app.copy_memory();
        let last = self.playing.reading().last.clone();
        let aside = match self.aside.take() {
            Some(mut aside) => {
                aside.app.go_on_with(&memory)?;
                aside
            }
            None => {
                let mut recording = Vec::new();
                self.header.write(&mut recording);
                Entry::Memory(memory.into()).write(&mut recording);
                Box::new(Self::load(recording, &self.module, |identity| {
                    let library = self.libraries.get(identity).cloned();
                    library.ok_or_else(|| format!("the guest had no library {identity}"))
                })?)
            }
        };
        aside.playing.reading().last = last;
        Ok(self.aside.insert(aside))
    }

    /// Gives the guest `frames` nobody gave it as it was recorded, steps it once and answers what it
    /// sent. This ends the replay: from here on each import answers as it last did, so its clock
    /// stands.
    pub fn ask(&mut self, frames: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, String> {
        self.playing.reading().alone = true;
        self.app.deliver(frames);
        self.app.step()?;
        Ok(self.app.take_outbound())
    }

    /// The surfaces the guest presented since this was last asked, as they show.
    pub fn take_presented(&mut self) -> Vec<PresentedTexture> {
        let presented = self.app.take_presented();
        presented
            .into_iter()
            .filter_map(|surface| self.app.presented_surface(surface))
            .collect()
    }

    /// When the next step begins, since the guest did, or None once the recording ends.
    pub fn next_at(&mut self) -> Result<Option<Duration>, String> {
        if self.started.is_some() {
            return Ok(self.started);
        }
        let mut reading = self.playing.reading();
        loop {
            match reading.peek()? {
                Some(Entry::Delivered(_)) => {
                    let Some(Entry::Delivered(frames)) = reading.take()? else {
                        unreachable!("the entry peeked at");
                    };
                    for frame in frames {
                        if let Given::Frame(frame) = frame {
                            reading.delivered.push(frame.into_owned());
                        }
                    }
                }
                Some(Entry::Began { at, .. }) => return Ok(Some(*at)),
                Some(Entry::Memory(_)) => {
                    let memory = reading.take()?;
                    // Another gpu answers one that draws otherwise.
                    let alike = reading.same && reading.drawn_whole.is_none();
                    if alike && memory != Some(Entry::Memory(self.app.copy_memory().into())) {
                        return Err("the guest's memory differs from what it was".to_owned());
                    }
                }
                Some(entry) => {
                    return Err(format!("the recording has {entry:?} between two steps"));
                }
                None => return Ok(None),
            }
        }
    }

    /// Runs the next step, or None once the recording ends. An error is where the guest did
    /// something else than it did when it was recorded, and what, and nothing after it is run.
    pub fn step(&mut self) -> Result<Option<Step>, String> {
        if let Some(differs) = &self.differs {
            return Err(differs.clone());
        }
        let step = self.run();
        self.differs = step.as_ref().err().cloned();
        step
    }

    /// The imports the guest called in the step that differs, up to the one it differs at.
    pub fn differing(&self) -> Vec<MethodId> {
        self.playing.reading().called.clone()
    }

    fn run(&mut self) -> Result<Option<Step>, String> {
        let Some(at) = self.next_at()? else {
            return Ok(None);
        };
        let call = match self.started.take() {
            Some(_) => Call::Start,
            None => match self.playing.reading().take()? {
                Some(Entry::Began { call, .. }) => call,
                _ => unreachable!("the step that begins at a time"),
            },
        };
        let delivered = std::mem::take(&mut self.playing.reading().delivered);
        self.app.deliver(delivered.clone());
        if let Some(device) = &self.device {
            // What it waits on is done, so what the step hears of it is the same each time.
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
        }
        let app = &mut self.app;
        let run = || match call {
            Call::Start => app.start(),
            Call::Step => app.step(),
            Call::Shutdown => {
                app.stop();
                Ok(())
            }
        };
        let limit = match self.playing.reading().reader.step_ends() {
            true => FINISHED,
            false => UNFINISHED,
        };
        let ran = within(limit, self.interrupter.clone(), run);
        let ended = self.playing.reading().ended.take();
        let (took, end) = match ended {
            Some(Ended::Differs(differs)) => return Err(differs),
            Some(Ended::Cut) => (Duration::ZERO, End::Unfinished),
            Some(Ended::As { took, failure }) => (took, failure.map_or(End::Returned, End::Failed)),
            // It was interrupted: as it was when it was recorded, if that is where that ends.
            None => match self.playing.reading().peek()? {
                None => (Duration::ZERO, End::Hangs),
                Some(_) => {
                    let why = ran.err().unwrap_or_default();
                    return Err(format!(
                        "the step did not end, as it did when recorded: {why}"
                    ));
                }
            },
        };
        Ok(Some(Step {
            call,
            at,
            took,
            delivered,
            sent: self.app.take_outbound(),
            called: std::mem::take(&mut self.playing.reading().called),
            end,
        }))
    }
}

/// What `run` answers, interrupted after `limit`.
fn within<T>(limit: Duration, interrupter: Interrupter, run: impl FnOnce() -> T) -> T {
    let (done, waits) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            if waits.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
                interrupter.interrupt();
            }
        });
        let ran = run();
        drop(done);
        ran
    })
}

/// The recording being played, which the guest's calls and `Replay` read in turn.
#[derive(Clone)]
struct Playing(Arc<Mutex<Reading>>);

struct Reading {
    reader: Reader<'static>,
    /// The entry read ahead.
    next: Option<Entry<'static>>,
    /// The imports the guest calls next that answered nothing.
    passing: u64,
    hash: Hash,
    called: Vec<MethodId>,
    /// How the step ended, once it did.
    ended: Option<Ended>,
    /// Whether the guest does what is in no recording: as it is linked, or for `Replay::ask`.
    alone: bool,
    /// The memory the recording begins with, until the guest has it.
    resumes: Option<Vec<u8>>,
    /// Whether the guest is of the module recorded.
    same: bool,
    /// What each import last answered, but for those that answered nothing.
    last: HashMap<MethodId, Answer<'static>>,
    /// The frames the next step is given, as far as they were read.
    delivered: Vec<Vec<u8>>,
    /// Where the guest draws (`Replay::drawn`), whether it draws each frame whole.
    drawn_whole: Option<bool>,
}

enum Ended {
    /// As the recording says.
    As {
        took: Duration,
        failure: Option<String>,
    },
    /// Where the recording ends within it.
    Cut,
    /// Not as the recording says.
    Differs(String),
}

impl Playing {
    fn reading(&self) -> MutexGuard<'_, Reading> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Reading {
    fn peek(&mut self) -> Result<Option<&Entry<'static>>, String> {
        while self.next.is_none() {
            self.next = match self.reader.next()? {
                // Its host's, which the guest knows nothing of.
                Some(Entry::Framed(_) | Entry::Shown { .. }) => continue,
                None => break,
                next => next,
            };
        }
        Ok(self.next.as_ref())
    }

    fn take(&mut self) -> Result<Option<Entry<'static>>, String> {
        self.peek()?;
        Ok(self.next.take())
    }

    /// What the recording answers the call of `import` that brought the guest's hash to what it is.
    fn answer(&mut self, import: MethodId) -> Result<Answer<'static>, Ended> {
        while self.passing == 0 {
            match self.peek().map_err(Ended::Differs)? {
                None => return Err(Ended::Cut),
                Some(Entry::Passed(count)) => {
                    self.passing = *count;
                    self.next = None;
                }
                Some(Entry::Answered {
                    import: recorded,
                    tag,
                    ..
                }) => {
                    let (recorded, tag) = (*recorded, *tag);
                    if recorded != import {
                        return Err(Ended::Differs(format!(
                            "the guest called {import:#010x} where it had called {recorded:#010x}"
                        )));
                    }
                    if tag != self.hash.tag() {
                        return Err(Ended::Differs(format!(
                            "the guest did something else before it called {import:#010x}, or \
                             called it with other arguments"
                        )));
                    }
                    let Some(Entry::Answered { answer, .. }) = self.next.take() else {
                        unreachable!("the entry peeked at");
                    };
                    self.last.insert(import, answer.clone());
                    return Ok(answer);
                }
                Some(_) => {
                    return Err(Ended::Differs(format!(
                        "the guest called {import:#010x} where it had called nothing more"
                    )));
                }
            }
        }
        self.passing -= 1;
        Ok(Answer::Nothing)
    }

    /// What `import` answers a guest that draws: none for what its gpu does, and what the step's
    /// next answer to it was for the rest, or its last where that step asked no more.
    fn drawing(&mut self, import: MethodId, whole: bool) -> Option<Answer<'static>> {
        match import {
            AGE if whole => return Some(Answer::Number(0)),
            tape::WAIT => return Some(Answer::Nothing),
            tape::CLOCK | tape::RANDOM => {}
            _ => return None,
        }
        while let Ok(Some(Entry::Passed(_) | Entry::Answered { .. })) = self.peek() {
            if let Some(Entry::Answered {
                import: recorded,
                answer,
                ..
            }) = self.next.take()
                && recorded == import
            {
                self.last.insert(import, answer.clone());
                return Some(answer);
            }
        }
        Some(self.last.get(&import).cloned().unwrap_or(Answer::Nothing))
    }

    /// How the step ended, which returned or not, by the recording.
    fn end(&mut self, returned: bool, failure: Option<&str>) -> Result<Ended, String> {
        if self.drawn_whole.is_some() {
            while let Some(Entry::Passed(_) | Entry::Answered { .. }) = self.peek()? {
                self.next = None;
            }
        }
        if self.passing > 0 {
            return Err("the guest called less than it had".to_owned());
        }
        match self.take()? {
            // It ended where the recording is cut off: all it did until then came out alike.
            None => Ok(Ended::Cut),
            Some(Entry::Ended {
                hash,
                took,
                returned: recorded,
                failure: why,
            }) => {
                if returned != recorded {
                    return Err(match failure.map(str::to_owned).or(why.map(Into::into)) {
                        Some(why) if returned => {
                            format!("the step returned, where it had stopped: {why}")
                        }
                        Some(why) => format!("the step stopped, where it had returned: {why}"),
                        None => "the step ended otherwise than it had".to_owned(),
                    });
                }
                if self.drawn_whole.is_none() && hash != self.hash.whole() {
                    return Err("the guest called or sent something else than it had".to_owned());
                }
                Ok(Ended::As {
                    took,
                    failure: why.map(Into::into),
                })
            }
            Some(entry) => Err(format!("the step ended where it had gone on: {entry:?}")),
        }
    }
}

impl Recorder for Playing {
    fn tape(&self, _: Loading<'_>) -> Option<Box<dyn Tape>> {
        Some(Box::new(self.clone()))
    }
}

impl Tape for Playing {
    fn resumes(&mut self) -> Option<Vec<u8>> {
        self.reading().resumes.take()
    }

    fn delivered(&mut self, _: &[Vec<u8>]) {}

    fn began(&mut self, _: Call) {
        let mut reading = self.reading();
        reading.hash = Hash::default();
        reading.called.clear();
    }

    fn called(&mut self, called: &Called<'_>) -> Option<Answer<'static>> {
        let mut reading = self.reading();
        if reading.alone {
            let last = reading.last.get(&called.import).cloned();
            return Some(last.unwrap_or(Answer::Nothing));
        }
        if let Some(whole) = reading.drawn_whole {
            reading.called.push(called.import);
            return reading.drawing(called.import, whole);
        }
        reading.hash.called(called);
        reading.called.push(called.import);
        Some(reading.answer(called.import).unwrap_or_else(|ended| {
            let why = match &ended {
                Ended::Differs(differs) => differs.clone(),
                _ => "the recording ends here".to_owned(),
            };
            reading.ended.get_or_insert(ended);
            Answer::Trap(why.into())
        }))
    }

    fn answered(&mut self, _: Answer<'_>) {}

    fn sent(&mut self, frame: &[u8]) {
        self.reading().hash.sent(frame);
    }

    fn ended(&mut self, returned: bool, failure: Option<&str>) -> bool {
        let mut reading = self.reading();
        if reading.ended.is_none() && !reading.alone {
            let ended = reading.end(returned, failure);
            reading.ended = Some(ended.unwrap_or_else(Ended::Differs));
        }
        false
    }
}
