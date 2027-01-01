//! Workers: work an app runs off its own thread, in an instance of a module of its own, since a
//! guest is single-threaded (projects/be3/decisions/guests_are_single_threaded.md;
//! projects/be3/guides/adding_an_app.md, Workers). A worker is a function: it takes a job and
//! returns its answer. be-sdk re-exports it as `be_sdk::worker`.
//!
//! - The app names each worker module in its manifest's `workers`, and its BUCK file builds and
//!   stages it (`app(workers = ...)`).
//! - A crate both sides depend on names the worker, with the types of its jobs and answers, as a
//!   `Worker` constant.
//! - The worker crate implements `Work`, and its `worker.rs` exports it with
//!   `be_sdk_worker::worker!`, the module's entry point. It has WASI and its libraries, but no
//!   gpu, and may take as long as a job needs without holding up the app's frames.
//! - The app awaits `Worker::call`.
//! - A worker whose jobs are about a file holds the last few open (`HeldFiles`).

use std::{
    any::type_name,
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    future::Future,
    marker::PhantomData,
    rc::Rc,
};

use be_wasm_ops::{Carried, Frames, OpError, carried_alone, guest};
use be_wasm_sandbox_api::sandbox::{Config, Module, guest::Instance};
use be_wasm_schema::{Decode, Encode};

mod files;

pub use files::{HELD_FILES, HeldFile, HeldFiles};

#[doc(hidden)]
pub mod __private {
    pub use be_wasm_guest_abi::{Flow, Guest, Waker, guest};
}

/// The most bytes a worker's memory may hold, as for an app; the host holds it to that too.
const MEMORY_LIMIT: u64 = 1 << 30;

/// Why a call failed on a host that grants the app no sandbox, or in a test that does not serve the
/// worker (`Worker::serve_for_testing`).
pub const NO_WORKERS: &str = "this host runs no workers";

fn encode<T: Encode>(value: &T) -> Vec<u8> {
    Carried::of(value).alone()
}

fn decode<T: for<'de> Decode<'de>>(bytes: &[u8]) -> Result<T, String> {
    let failed = |why: String| format!("a {} did not decode: {why}", type_name::<T>());
    let carried = carried_alone(bytes).map_err(|error| failed(error.to_string()))?;
    be_wasm_schema::decode(carried).map_err(|error| failed(error.to_string()))
}

/// One of the app's worker modules, which answers each `Job` with an `Answer` (`Work`).
pub struct Worker<Job, Answer> {
    module: &'static str,
    _function: PhantomData<fn(Job) -> Answer>,
}

impl<Job, Answer> Worker<Job, Answer> {
    /// The worker module `module`, as the app's manifest names it under `workers`, such as
    /// `"tiles.wasm"`.
    pub const fn new(module: &'static str) -> Self {
        Self {
            module,
            _function: PhantomData,
        }
    }

    pub const fn module(&self) -> &'static str {
        self.module
    }
}

impl<Job: Encode, Answer: for<'de> Decode<'de> + 'static> Worker<Job, Answer> {
    /// Runs the worker on `job`, sent at once: its answer, or why the worker stopped before giving
    /// one (it could not start, trapped or panicked).
    ///
    /// Every call of the module in the app shares one instance, started by the first, which runs
    /// the jobs in the order they were sent. One that stops fails every call waiting for it, and
    /// the next call starts it anew. Dropping the future drops the answer, but the worker still
    /// runs the job, so an app that may change its mind sends few at once.
    pub fn call(&self, job: &Job) -> impl Future<Output = Result<Answer, String>> + 'static {
        let (answered, answer) = guest::oneshot();
        let job = encode(job);
        let served = SERVED.with_borrow(|served| served.get(self.module).cloned());
        match served {
            Some(run) => answered.send((run.borrow_mut())(&job)),
            None => Running::of(self.module).call(job, answered),
        }
        async move {
            let answer = answer.await.ok_or("the worker was let go of")?;
            decode(&answer?)
        }
    }
}

type Answered = Result<Vec<u8>, String>;

thread_local! {
    /// The running instance of each worker module, by the executor whose app called it (so one
    /// test's app never finds another's) and the module.
    static RUNNING: RefCell<HashMap<(u64, &'static str), Rc<Running>>> = RefCell::default();
}

/// A worker module's instance.
struct Running {
    instance: Instance,
    /// The calls it has not answered, oldest first: it answers in the order it was asked.
    waiting: RefCell<VecDeque<guest::Sender<Answered>>>,
    stopped: Cell<bool>,
}

impl Running {
    /// The running instance of `module`, started if none runs.
    fn of(module: &'static str) -> Rc<Self> {
        let key = (guest::executor(), module);
        if let Some(running) = RUNNING.with_borrow(|running| running.get(&key).cloned())
            && !running.stopped.get()
        {
            return running;
        }
        let running = Rc::new(Self {
            instance: Instance::new(
                // Its root hands an app its own workers, by the names its manifest gives them.
                Module::Named(module.to_owned()),
                Config {
                    name: format!("worker {module}"),
                    memory_limit: MEMORY_LIMIT,
                    grants: Vec::new(),
                    between_passes: false,
                    pure: None,
                },
            ),
            waiting: RefCell::default(),
            stopped: Cell::new(false),
        });
        RUNNING.with_borrow_mut(|held| held.insert(key, Rc::clone(&running)));
        guest::spawn(Rc::clone(&running).hear());
        running
    }

    fn call(&self, job: Vec<u8>, answered: guest::Sender<Answered>) {
        self.waiting.borrow_mut().push_back(answered);
        self.instance.send(Frames(vec![job]));
    }

    /// Hands each answer to the call it answers, until the instance stops, which fails the rest.
    async fn hear(self: Rc<Self>) {
        let why = loop {
            match self.instance.next().await {
                Ok(Ok(answers)) => {
                    for answer in answers.0 {
                        let answered = self.waiting.borrow_mut().pop_front();
                        if let Some(answered) = answered {
                            answered.send(Ok(answer));
                        }
                    }
                }
                Ok(Err(why)) => break why,
                Err(OpError::Unsupported) => break NO_WORKERS.to_owned(),
                Err(error) => break format!("the host did not answer: {error:?}"),
            }
        };
        self.stopped.set(true);
        for answered in self.waiting.take() {
            answered.send(Err(why.clone()));
        }
    }
}

type Run = Rc<RefCell<dyn FnMut(&[u8]) -> Answered>>;

thread_local! {
    /// The workers a test on this thread serves in its own instance.
    static SERVED: RefCell<HashMap<&'static str, Run>> = RefCell::default();
}

impl<Job: for<'de> Decode<'de> + 'static, Answer: Encode + 'static> Worker<Job, Answer> {
    /// Has `run` answer this worker's calls on this thread, as each is made, in place of an
    /// instance of its module: an error is why it stopped. For be-sdk-test's
    /// `BeuiTest::serve_worker`.
    #[doc(hidden)]
    pub fn serve_for_testing(&self, mut run: impl FnMut(Job) -> Result<Answer, String> + 'static) {
        let run: Run = Rc::new(RefCell::new(move |job: &[u8]| {
            run(decode(job)?).map(|answer| encode(&answer))
        }));
        SERVED.with_borrow_mut(|served| served.insert(self.module, run));
    }
}

/// What a worker module does: a function from a job to its answer, with whatever it keeps between
/// jobs (a cache, a library it started), made by `Default` as it starts. Export it with `worker!`.
/// A panic stops the worker, and fails the calls waiting for it with why; so does a job that does
/// not decode.
pub trait Work: Default + 'static {
    type Job: for<'de> Decode<'de>;
    type Answer: Encode;

    fn run(&mut self, job: Self::Job) -> Self::Answer;
}

/// Runs a `Work` as a guest: what `worker!` exports.
#[doc(hidden)]
pub struct Exported<W>(W);

impl<W: Work> be_wasm_guest_abi::Guest for Exported<W> {
    fn start(_: be_wasm_guest_abi::Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self(W::default()))
    }

    fn step(
        &mut self,
        jobs: Vec<Vec<u8>>,
        answers: &mut Vec<Vec<u8>>,
    ) -> Result<be_wasm_guest_abi::Flow, String> {
        for job in jobs {
            answers.push(encode(&self.0.run(decode(&job)?)));
        }
        Ok(be_wasm_guest_abi::Flow::Running)
    }
}

/// The entry point of a worker module: exports `$work`, a `Work`, as the module's `start`.
/// A worker crate calls it in its `worker.rs` alone, which buck links into the module
/// (`worker()`), so the app and tests that depend on the crate link no second entry point
/// (projects/be3/guides/adding_an_app.md, Workers).
#[macro_export]
macro_rules! worker {
    ($work:ty) => {
        $crate::__private::guest!($crate::Exported<$work>);
    };
}
