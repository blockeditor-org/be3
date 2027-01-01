//! The block stack's instance, which a root spawns with its grants and talks `be3:stack` to
//! (projects/be3/plans/host_as_platform_adapter.md, The block stack): a staged app with no editors
//! (projects/be3/crates/be-host-stack-instance), granted a directory of its own (`STACK_FILES`), timers, the
//! network and the sandbox, for its type modules. The root speaks to it as the host of its
//! calls: a connection of its own over the instance's frames.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    future::{Future, poll_fn},
    pin::{Pin, pin},
    rc::{Rc, Weak},
    task::{Poll, Waker},
};

use be_lib_ui_types::{CanvasTouch, ThemeKind};
use be_wasm_host_types::{DisplayChange, InStep, PictureSize, ShownNotices};
use be_wasm_ops::ids::BlockId;
use be_wasm_ops::{Connection, Incoming, OpId, Outcome, Side, Ticket};
use be_wasm_root_api::host::guest as host;
use be_wasm_sandbox_api::sandbox::{Config, Grant, Module, SandboxGrant, guest::Instance};
use be_wasm_stack_api::{
    BlockCatalog, CoreCommand, CoreSecret, CoreView, DeviceSettings, EditorApp, EditorAsks, Given,
    OpenedEditor, PlacedAfter, PreviewedHeads, SavingState, SecretCommand, Shown, ShownChild,
    StackStateShown, StartConfig, services::embed::Call as services_call, stack::embed as stack,
};

/// What the instance calls of its root (`be3:stack`'s `services`).
mod services {
    pub(super) use super::services_call as Call;
}

/// The directory the host keeps for the stack under its own, preopened to it as `/data`.
pub const STACK_FILES: &str = "stack";

/// The most bytes the stack's memory may hold.
const STACK_MEMORY: u64 = 2 << 30;

/// How many type modules the stack may run at once, and the most bytes their memories may hold
/// together: it runs one for each block type staged, each of which may hold 1 GiB
/// (be-block-type-host's `sandboxed`).
const TYPE_MODULES: u32 = 256;
const TYPE_MODULES_MEMORY: u64 = 256 << 30;

/// The block stack's instance, held while the root holds it: dropping the last stops it at
/// once, so a root stops it first (`stop`) to keep what its open blocks hold.
#[derive(Clone)]
pub struct Stack(Rc<Spoken>);

struct Spoken {
    instance: Instance,
    connection: RefCell<Connection>,
    /// The calls made of it, by op, until it answers each: its answer once it did, and the
    /// task awaiting it.
    calls: RefCell<HashMap<OpId, Answering>>,
    /// Why it stopped, once it did, which every call then fails with.
    failure: RefCell<Option<String>>,
    /// The tasks waiting for it to stop (`WeakStack::stopped`), woken once it does.
    stopping: RefCell<Vec<Waker>>,
    /// Its `services` calls that wait for their answer (`MAX_SERVICE_REQUESTS`).
    desk: Rc<Desk>,
    /// What it shows the person, as its `core` answers have made it, each of which says only
    /// what changed.
    core: RefCell<CoreView>,
}

/// An instance held without keeping it alive: what a task that waits on something else (its
/// host) holds of it, so an instance the root lets go of is dropped.
#[derive(Clone)]
pub struct WeakStack(Weak<Spoken>);

impl WeakStack {
    /// The instance, while something holds it and it has not stopped.
    pub fn upgrade(&self) -> Option<Stack> {
        self.0
            .upgrade()
            .map(Stack)
            .filter(|stack| stack.failure().is_none())
    }

    /// Whether it started, once its module is loaded and linked: false for one gone before it did.
    /// How long that takes is its host's to answer for, not its own.
    pub async fn started(&self) -> bool {
        let Some(spoken) = self.0.upgrade() else {
            return false;
        };
        let started = spoken.instance.started();
        drop(spoken);
        matches!(self.unless_gone(started).await, Some(Ok(Ok(()))))
    }

    /// Whether nothing holds the instance any more, so it was dropped, which stops it.
    pub fn dropped(&self) -> bool {
        self.0.strong_count() == 0
    }

    /// Whether the instance is gone: dropped, or stopped (`Stack::failure`).
    pub fn gone(&self) -> bool {
        self.upgrade().is_none()
    }

    /// `future`'s output, or none once the instance is gone first: what a task waiting on its
    /// host for the instance races, holding nothing that keeps it alive.
    pub async fn unless_gone<T>(&self, future: impl Future<Output = T>) -> Option<T> {
        let mut future = std::pin::pin!(future);
        poll_fn(|context| {
            if let Poll::Ready(output) = future.as_mut().poll(context) {
                return Poll::Ready(Some(output));
            }
            match self.0.upgrade() {
                Some(spoken) if spoken.failure.borrow().is_none() => {
                    spoken.stopping.borrow_mut().push(context.waker().clone());
                    Poll::Pending
                }
                // Dropped, or stopped.
                Some(_) | None => Poll::Ready(None),
            }
        })
        .await
    }
}

/// A call started, until its answer is taken: one let go of unanswered is cancelled, as
/// dropping a call to the host cancels it.
struct Waiting {
    stack: Stack,
    op: OpId,
}

impl Waiting {
    /// The answer to the call `ticket` started, once it comes.
    async fn answer<T: for<'any> be_wasm_schema::Decode<'any>>(
        self,
        ticket: Ticket<T>,
    ) -> Result<T, String> {
        let spoken = &self.stack.0;
        let outcome = poll_fn(|context| {
            if let Some(failure) = &*spoken.failure.borrow() {
                return Poll::Ready(Err(failure.clone()));
            }
            let mut calls = spoken.calls.borrow_mut();
            let Some(answering) = calls.get_mut(&self.op) else {
                return Poll::Ready(Err("the call was let go of".to_owned()));
            };
            match answering.outcome.take() {
                Some(outcome) => {
                    calls.remove(&self.op);
                    Poll::Ready(Ok(outcome))
                }
                None => {
                    answering.waker = Some(context.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await?;
        ticket
            .decode(outcome)
            .map_err(|error| format!("the stack did not answer: {error:?}"))
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let waiting = self.stack.0.calls.borrow_mut().remove(&self.op);
        let unanswered = waiting.is_some_and(|waiting| waiting.outcome.is_none());
        if unanswered && self.stack.0.failure.borrow().is_none() {
            self.stack.0.connection.borrow_mut().cancel(self.op);
            self.stack.send();
        }
    }
}

#[derive(Default)]
struct Answering {
    outcome: Option<Outcome>,
    waker: Option<Waker>,
}

/// How long an instance must have run, on the frame clock, for another to be spawned in its
/// place once it stops (`respawns`).
pub const RESPAWN_AFTER: std::time::Duration = std::time::Duration::from_secs(30);

/// Whether a root spawns another instance in place of one that started at `started` and
/// stopped at `stopped`, on the frame clock: not one that stopped within `RESPAWN_AFTER` of
/// starting, as the next would most likely stop the same way, over and over.
pub fn respawns(started: std::time::Duration, stopped: std::time::Duration) -> bool {
    stopped.saturating_sub(started) >= RESPAWN_AFTER
}

use be_wasm_stack_api::{STAGED_APP, STAGED_ENTRY};
use uuid::Uuid;

impl Stack {
    /// Spawns the staged block stack's instance (`STAGED_APP`), as `spawn` does.
    pub fn spawn_staged() -> Self {
        Self::spawn(STAGED_APP, STAGED_ENTRY)
    }

    /// Spawns the staged app `app`'s module `module`, the block stack's instance, with its
    /// grants, the type modules staged (`staged::read`) among them, hearing what it sends from
    /// then on.
    pub fn spawn(app: &str, module: &str) -> Self {
        let instance = Instance::new(
            Module::Named(module.to_owned()),
            Config {
                name: app.to_owned(),
                memory_limit: STACK_MEMORY,
                grants: vec![
                    Grant::Files(STACK_FILES.to_owned()),
                    Grant::Timers,
                    Grant::Net,
                    Grant::Sandbox(SandboxGrant {
                        modules: crate::staged::type_modules(),
                        instances: TYPE_MODULES,
                        memory: TYPE_MODULES_MEMORY,
                    }),
                ],
                // It serves the root as be-host served it, between the root's passes
                // (`Root::frame`).
                between_passes: true,
                pure: None,
            },
        );
        let stack = Self(Rc::new(Spoken {
            instance,
            connection: RefCell::new(Connection::new(Side::Host)),
            calls: RefCell::default(),
            failure: RefCell::default(),
            stopping: RefCell::default(),
            desk: Rc::default(),
            core: RefCell::default(),
        }));
        stack.listen();
        stack
    }

    /// Starts its stack for `config` (`be3:stack`'s `start`).
    pub fn start(&self, config: StartConfig) -> Answer<()> {
        self.ask(|connection| stack::start(connection, config))
    }

    /// Stops its stack once it took in what it was sent (`taken_in`), answering with what it left
    /// once what its open blocks held is kept, so the root may let it go.
    pub async fn stop(&self) -> Result<be_wasm_stack_api::StackStopped, String> {
        self.taken_in().await;
        self.ask(stack::stop).await
    }

    /// Answers once it took in all it was sent until now, what the apps sent it over the grants of
    /// their editors too, which nothing orders the root's own calls of it against: a call that
    /// must count an app's last edits is made after. It says nothing of input an app has yet to take
    /// in, which `input_taken` waits for, nor of work it may go on with for as long as it runs
    /// (indexing, sending what waits).
    pub async fn taken_in(&self) {
        // One that stopped has nothing left to take in.
        let _ = self.0.instance.taken_in().await;
    }

    /// Why it stopped, if it did.
    pub fn failure(&self) -> Option<String> {
        self.0.failure.borrow().clone()
    }

    /// Stops it for `why`, as one that trapped stops: every call of it waiting fails, and what
    /// waits on it ends (`WeakStack::unless_gone`), so the root lets go of it, which drops it, and
    /// may spawn another in its place. The Running Apps panel's Kill and Crash ask for it.
    pub fn crash(&self, why: String) {
        self.fail(why);
    }

    /// It, held without keeping it alive.
    pub fn downgrade(&self) -> WeakStack {
        WeakStack(Rc::downgrade(&self.0))
    }

    /// Starts the call `make` makes of it now, sent at once, so calls go out in the order they
    /// are made and an answer that comes before it is awaited is kept: its answer once awaited.
    /// Dropped unanswered, awaited or not, it is cancelled.
    fn ask<T: for<'any> be_wasm_schema::Decode<'any> + 'static>(
        &self,
        make: impl FnOnce(&mut Connection) -> Ticket<T>,
    ) -> Answer<T> {
        let ticket = make(&mut self.0.connection.borrow_mut());
        self.0
            .calls
            .borrow_mut()
            .insert(ticket.op(), Answering::default());
        let waiting = Waiting {
            stack: self.clone(),
            op: ticket.op(),
        };
        self.send();
        Box::pin(waiting.answer(ticket))
    }

    /// Sends what was called of it since: outside an executor's step, where nothing can be
    /// sent, it goes with the next send.
    fn send(&self) {
        if !be_wasm_ops::guest::stepping() {
            return;
        }
        let frames = self.0.connection.borrow_mut().take_outbound();
        if frames.is_empty() {
            return;
        }
        self.0.instance.send(be_wasm_ops::Frames(frames));
    }

    /// Hears what it sends until it stops or is let go of: the answers to the root's calls.
    fn listen(&self) {
        let stack = Rc::downgrade(&self.0);
        be_wasm_ops::guest::spawn(async move {
            loop {
                let Some(spoken) = stack.upgrade() else {
                    return;
                };
                let next = spoken.instance.next();
                drop(spoken);
                let heard = next.await;
                let Some(spoken) = stack.upgrade() else {
                    return;
                };
                let stack = Self(spoken);
                match heard {
                    Ok(Ok(frames)) => stack.heard(frames),
                    Ok(Err(why)) => return stack.fail(why),
                    Err(error) => return stack.fail(format!("the sandbox answered {error:?}")),
                }
            }
        });
    }

    /// Takes in what it sent: the answers to the root's calls, and what the connection says
    /// back of its own (a credit), which goes out with the next call.
    fn heard(&self, be_wasm_ops::Frames(frames): be_wasm_ops::Frames) {
        let mut connection = self.0.connection.borrow_mut();
        for frame in frames {
            if let Err(error) = connection.receive(&frame) {
                drop(connection);
                return self.fail(format!(
                    "the stack sent a frame that does not decode: {error:?}"
                ));
            }
        }
        let mut asked = Vec::new();
        while let Some(event) = connection.next_event() {
            match event {
                Incoming::Completed { op, outcome } => {
                    if let Some(answering) = self.0.calls.borrow_mut().get_mut(&op) {
                        answering.outcome = Some(outcome);
                        if let Some(waker) = answering.waker.take() {
                            waker.wake();
                        }
                    }
                }
                // What it asks of the platform (`services`), which the root serves it; any other
                // call of its is refused (`accept`).
                Incoming::Started(started) => {
                    if let Some(call) = services::Call::accept(&mut connection, started) {
                        asked.push(call);
                    }
                }
                _ => {}
            }
        }
        drop(connection);
        for call in asked {
            self.serve(call);
        }
        self.send();
    }

    /// Does what the instance asked of the platform with the root's own host, each for the
    /// root's instance its editor runs in, whose app the host knows, once the root checked that
    /// instance runs the app the call names: a file picked or saved
    /// (`host.pick-file`, `host.save-file`), answered when the person did; a link opened as an
    /// app's (`host.open-page`) and what it copied put on the clipboard (`host.copy`), answered
    /// at once, the app's staged data read (`host.read-file`), a word looked up in the dictionary staged
    /// beside the apps (`dictionary`), the device's
    /// notifications turned on or off (`host.set-push-device`), and a browser asked to keep the
    /// device's storage (`host.keep-storage`). Past `MAX_SERVICE_REQUESTS` waiting, a call is
    /// refused. An answer goes to the call that asked alone, by its op; one the instance stopped or let go of meanwhile is dropped.
    fn serve(&self, call: services::Call) {
        // A call naming an instance that does not run the app it says is refused: the root
        // serves the instance only the apps it opened editors in.
        let (instance, app) = match &call {
            services::Call::PickFile { instance, app, .. }
            | services::Call::SaveFile { instance, app, .. }
            | services::Call::OpenLink { instance, app, .. }
            | services::Call::Copy { instance, app, .. }
            | services::Call::ReadData { instance, app, .. }
            | services::Call::LookUp { instance, app, .. }
            | services::Call::KeepStorage { instance, app, .. }
            | services::Call::SetPushDevice { instance, app, .. } => (*instance, app.clone()),
        };
        if !crate::embedded::runs(instance, &app) {
            let (op, outcome) = call.refuse(be_wasm_ops::OpError::Denied);
            self.0.connection.borrow_mut().complete(op, outcome);
            return;
        }
        let Some(place) = Desk::take(&self.0.desk) else {
            let (op, outcome) = call.refuse(be_wasm_ops::OpError::Denied);
            self.0.connection.borrow_mut().complete(op, outcome);
            return;
        };
        let stack = Rc::downgrade(&self.0);
        be_wasm_ops::guest::spawn(async move {
            let answered = match call {
                services::Call::PickFile {
                    instance,
                    block,
                    filter,
                    reply,
                    ..
                } => {
                    // The file picked is stored in the editor's block as a dropped one is.
                    let picked = match host::pick_file(instance, filter).await {
                        Ok(Ok(Some(file))) => Ok(store_file(block, &file).await.map(Some)),
                        Ok(picked) => Ok(picked.map(|_| None)),
                        Err(error) => Err(error),
                    };
                    Box::new(move |connection: &mut Connection| match picked {
                        Ok(picked) => reply.send(
                            connection,
                            &be_sdk_api::ops::encode::<be_sdk_api::StoredPick>(&picked),
                        ),
                        Err(error) => reply.fail(connection, error),
                    }) as Box<dyn FnOnce(&mut Connection)>
                }
                services::Call::SaveFile {
                    instance,
                    file,
                    reply,
                    ..
                } => {
                    let saved = host::save_file(instance, file).await;
                    Box::new(move |connection: &mut Connection| match saved {
                        Ok(saved) => reply.send(connection, &saved),
                        Err(error) => reply.fail(connection, error),
                    })
                }
                services::Call::OpenLink { url, reply, .. } => {
                    let opened = host::open_page(url).await;
                    Box::new(move |connection: &mut Connection| match opened {
                        Ok(()) => reply.send(connection, &()),
                        Err(error) => reply.fail(connection, error),
                    })
                }
                services::Call::Copy { items, reply, .. } => {
                    let copied = host::copy(items).await;
                    Box::new(move |connection: &mut Connection| match copied {
                        Ok(()) => reply.send(connection, &()),
                        Err(error) => reply.fail(connection, error),
                    })
                }
                services::Call::ReadData { path, reply, .. } => {
                    let read = crate::staged::read_data(&app, path.as_deref()).await;
                    Box::new(move |connection: &mut Connection| reply.send(connection, &read))
                }
                services::Call::LookUp { text, reply, .. } => {
                    let said = crate::dictionary::look_up(text).await;
                    Box::new(move |connection: &mut Connection| reply.send(connection, &said))
                }
                services::Call::KeepStorage { ask, reply, .. } => {
                    let kept = host::keep_storage(ask).await;
                    Box::new(move |connection: &mut Connection| match kept {
                        Ok(kept) => reply.send(connection, &kept),
                        Err(error) => reply.fail(connection, error),
                    })
                }
                services::Call::SetPushDevice {
                    instance,
                    on,
                    reply,
                    ..
                } => {
                    let set = host::set_push_device(instance, on).await;
                    Box::new(move |connection: &mut Connection| match set {
                        Ok(set) => reply.send(connection, &set),
                        Err(error) => reply.fail(connection, error),
                    })
                }
            };
            // Its place is given back once the host is done, whatever it answered; a call the
            // instance canceled meanwhile holds its place till then, as the host still does it
            // (a dialog open on the platform, which nothing closes from here).
            drop(place);
            answer_while(&stack, |spoken| {
                answered(&mut spoken.connection.borrow_mut());
                Self(Rc::clone(spoken)).send();
            });
        });
    }

    /// It stopped for `why`: every call waiting fails with it, and every call after.
    fn fail(&self, why: String) {
        self.0.failure.borrow_mut().get_or_insert(why);
        for waker in self.0.stopping.take() {
            waker.wake();
        }
        for answering in self.0.calls.borrow_mut().values_mut() {
            if let Some(waker) = answering.waker.take() {
                waker.wake();
            }
        }
    }
}

/// How many of the instance's `services` calls wait for their answer: at most
/// `MAX_SERVICE_REQUESTS`, a place taken for each (`take`).
#[derive(Default)]
struct Desk {
    waiting: std::cell::Cell<usize>,
}

impl Desk {
    /// A place for one more call, none once `MAX_SERVICE_REQUESTS` wait.
    fn take(desk: &Rc<Self>) -> Option<Place> {
        if desk.waiting.get() >= be_wasm_stack_api::MAX_SERVICE_REQUESTS {
            return None;
        }
        desk.waiting.set(desk.waiting.get() + 1);
        Some(Place(Rc::downgrade(desk)))
    }
}

/// A call's place at the `Desk`, given back as it drops, whatever the call's outcome.
struct Place(Weak<Desk>);

impl Drop for Place {
    fn drop(&mut self) {
        if let Some(desk) = self.0.upgrade() {
            desk.waiting.set(desk.waiting.get().saturating_sub(1));
        }
    }
}

/// Answers through `held` while it is held: an answer for an instance let go of meanwhile is
/// dropped.
fn answer_while<T>(held: &Weak<T>, answer: impl FnOnce(&Rc<T>)) -> bool {
    let Some(held) = held.upgrade() else {
        return false;
    };
    answer(&held);
    true
}

#[cfg(test)]
mod tests;

/// What a call of the stack answers, once it does, or why it could not be asked.
pub type Answer<T> = Pin<Box<dyn Future<Output = Result<T, String>>>>;

thread_local! {
    /// The stack's instance the root reaches the block stack through: none until it spawned one
    /// (`reach_through`).
    static REACH: RefCell<Option<Stack>> = const { RefCell::new(None) };
    /// What the host told of the app that an instance reached later hears too (`Told`).
    static TOLD: RefCell<Told> = const { RefCell::new(Told { hurried: false, device: Vec::new() }) };
}

/// What the host told of the app (`relay_lifecycle`) that an instance reached later hears too, as
/// it reaches it (`reach_through`): what it last told of the device, and whether a hurried
/// stretch is under way.
#[derive(Debug, Default)]
struct Told {
    hurried: bool,
    /// The last of each `Lifecycle` told that says how the device is.
    device: Vec<be_wasm_host_types::Lifecycle>,
}

impl Told {
    fn hear(&mut self, change: be_wasm_host_types::Lifecycle) {
        use be_wasm_host_types::Lifecycle;
        match change {
            Lifecycle::Hurried => self.hurried = true,
            Lifecycle::Unhurried => self.hurried = false,
            Lifecycle::Rest { .. } | Lifecycle::Device(_) | Lifecycle::SavesHeld(_) => {
                self.device
                    .retain(|told| std::mem::discriminant(told) != std::mem::discriminant(&change));
                self.device.push(change);
            }
            Lifecycle::Background | Lifecycle::Foreground => {}
        }
    }

    /// What an instance reached now hears, in order.
    fn on_reach(&self) -> Vec<be_wasm_host_types::Lifecycle> {
        let mut heard = self.device.clone();
        if self.hurried {
            heard.push(be_wasm_host_types::Lifecycle::Hurried);
        }
        heard
    }
}

/// The stack's instance the root reaches now, if it spawned one yet (`reach_through`).
pub fn reach() -> Option<Stack> {
    REACH.with_borrow(Clone::clone)
}

/// Asks the stack's instance the root reaches with `call`, or answers why it cannot: the root
/// spawned none yet. Each call starts as it is made, so calls go out in the order they are made.
pub fn reached<T: 'static>(call: impl FnOnce(&Stack) -> Answer<T>) -> Answer<T> {
    match reach() {
        Some(stack) => call(&stack),
        None => Box::pin(async { Err(NO_STACK.to_owned()) }),
    }
}

/// How much of a file the host holds for the root the root reads from it and hands the stack at
/// a time (`store_file`).
const STORED_CHUNK: u32 = 1 << 20;

thread_local! {
    /// The number of the last file the root stored (`store_file`), which the stack writes
    /// each by.
    static STORED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Stores `file`, which the host holds for the root (dropped on its window, or picked for an
/// editor), as a part of `block`, the block of the editor it is for: a chunk at a time as the
/// host reads it off its frame thread (`host.read-dropped`) and the stack seals it
/// (`stack.store-dropped`), so neither the root nor the stack holds more than a chunk of it.
/// The host's file is let go of either way. Answered with the file as the editor hears it, its
/// part in be-wasm-ops' encoding.
pub async fn store_file(
    block: Uuid,
    file: &be_wasm_root_api::input::DroppedFile,
) -> Result<be_sdk_api::clipboard::StoredFile, String> {
    let writer = STORED.with(|stored| {
        stored.set(stored.get() + 1);
        stored.get()
    });
    let stored = match file.size {
        Some(size) => (stream_file(block, writer, file, size).await).map(|stored| (size, stored)),
        None => Err("the host cannot read it".to_owned()),
    };
    let _ = host::let_go_dropped(file.id).await;
    stored.map(
        |(size, (picture, stored))| be_sdk_api::clipboard::StoredFile {
            name: file.name.clone(),
            size,
            picture,
            stored,
        },
    )
}

/// The size of the picture it is, if it is one, and its part.
async fn stream_file(
    block: Uuid,
    writer: u64,
    file: &be_wasm_root_api::input::DroppedFile,
    size: u64,
) -> Result<(Option<(u32, u32)>, Vec<u8>), String> {
    let mut offset = 0;
    let mut picture = None;
    loop {
        let chunk = host::read_dropped(file.id, offset, STORED_CHUNK)
            .await
            .map_err(|error| error.to_string())??;
        if offset == 0 {
            picture = be_lib_picture_size::picture_size(&file.name, &chunk);
        }
        offset += chunk.len() as u64;
        let last = chunk.len() < STORED_CHUNK as usize || offset >= size;
        let written =
            reached(|stack| stack.store_dropped(block.into(), writer, chunk, last)).await??;
        if last {
            let part = written.ok_or_else(|| "the stack answered no part".to_owned())?;
            return Ok((picture, part));
        }
    }
}

/// Why a call of the stack made before the root spawned its instance is not answered.
pub const NO_STACK: &str = "the root reaches no block stack's instance yet";

/// Reaches the block stack through the instance `stack` from now on: set before anything asks it,
/// since what was asked already stays with the way it went, and set again for an instance
/// spawned in place of one, whose watches the root then starts afresh (`follow`). The
/// instance reached before is let go of: every call of it waiting, and every call after, fails
/// as though it stopped, so the watches of it end and let go of it, and it is dropped once the
/// root lets go of its own handles.
pub fn reach_through(stack: Stack) {
    let before = REACH.replace(Some(stack.clone()));
    crate::embedded::hear_catalog_through(stack.clone());
    crate::headless::hear_through(stack);
    // What drive waits on is the new stack's from now on, and a hurried stretch under way is
    // the new instance's too. Its calls start here, in order, before any `relay_lifecycle`
    // relays after: one relayed meanwhile (an `Unhurried`) goes after a `Hurried` told here,
    // not before it, which would leave the instance hurried.
    change_in_step(|relay| relay.reach_epoch += 1);
    if let Some(reached) = self::reach() {
        let told: Vec<Answer<()>> = TOLD
            .with_borrow(Told::on_reach)
            .into_iter()
            .map(|change| reached.lifecycle(change))
            .collect();
        if !told.is_empty() {
            be_wasm_ops::guest::spawn(async move {
                for answer in told {
                    let _ = answer.await;
                }
            });
        }
    }
    if let Some(before) = before
        && !reaches(&before)
    {
        before.fail("the root reaches the stack through another instance".to_owned());
    }
}

/// Whether the root reaches the stack through the instance `stack` still, not another spawned
/// in its place: a watch of an instance ends once it does not.
pub fn reaches(stack: &Stack) -> bool {
    reach().is_some_and(|now| Rc::ptr_eq(&now.0, &stack.0))
}

/// The host's answer to a call it started, a call it could not answer being why.
fn hosted<T, E: std::fmt::Debug>(call: impl Future<Output = Result<T, E>> + 'static) -> Answer<T> {
    Box::pin(async move { call.await.map_err(|error| format!("{error:?}")) })
}

/// What a render painted, for `Stack::keep_picture`: a frame of `surface` of the app `instance`,
/// shown in the app `placer`.
#[derive(Clone, Debug)]
pub struct Keep {
    pub placer: u64,
    pub instance: u64,
    pub surface: u32,
    /// The editors that drew it, as the stack knows them, and what the pictures in it show of other
    /// blocks (`Stack::given`).
    pub editors: Vec<be_wasm_stack_api::OpenedIn>,
    pub shown: Vec<Given>,
    /// What it is of, unless it is for its place alone and only offered to its placer.
    pub thumbnail: Option<Drawn>,
}

/// The block a picture is the thumbnail of, `width` by `height` pixels large.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub width: u32,
    pub height: u32,
    pub block: be_wasm_ops::ids::BlockId,
    pub app: String,
    pub source: Vec<u8>,
    /// Whether it was drawn in a light theme.
    pub light: bool,
    /// How large its block wants to be shown, if its editor says.
    pub intrinsic: Option<be_wasm_stack_api::IntrinsicSize>,
    /// Whether it shows nothing, as its block has nothing to picture.
    pub empty: bool,
}

impl Stack {
    /// Whether the person's changes are saved, once it differs from the generation `seen`.
    pub fn saving(&self, seen: u64) -> Answer<SavingState> {
        self.ask(|connection| stack::saving(connection, seen))
    }

    /// What the Block Stack State panel shows of it, once it differs from the generation
    /// `seen`.
    pub fn state(&self, seen: u64) -> Answer<StackStateShown> {
        self.ask(|connection| stack::state(connection, seen))
    }

    /// What the stack shows the person, once it differs from the generation `seen`: the stack's
    /// own view, which the root shows beside its host's (`host-view`). The stack sends only the
    /// fields that changed, which make the view this keeps: a change set newer than it is taken
    /// in, one it holds already (another caller asked first) is not.
    pub fn core(&self, seen: u64) -> Answer<CoreView> {
        let changes = self.ask(|connection| stack::core(connection, seen));
        let stack = self.clone();
        Box::pin(async move {
            let changes = changes.await?;
            let mut core = stack.0.core.borrow_mut();
            if changes.generation > core.generation {
                core.apply(changes);
            }
            Ok(core.clone())
        })
    }

    /// The stack's notices, once they differ from those of the generation `seen`, which the root
    /// shows beside its host's own.
    pub fn notices(&self, seen: u64) -> Answer<ShownNotices> {
        self.ask(|connection| stack::notices(connection, seen))
    }

    /// The person dismissed the stack's notice `id` (`notices`), or did what it offered.
    pub fn dismiss_notice(&self, id: u64) -> Answer<()> {
        self.ask(|connection| stack::dismiss_notice(connection, id))
    }

    /// The browser sign-in pages the stack asked to open since this was last answered, oldest
    /// first, once there are some, which the root opens through its host's `open-page` as
    /// sign-in pages.
    pub fn sign_in_pages(&self) -> Answer<Vec<String>> {
        self.ask(stack::sign_in_pages)
    }

    /// What the account's settings have this device do, once it differs from the generation
    /// `seen`.
    pub fn device_settings(&self, seen: u64) -> Answer<DeviceSettings> {
        self.ask(|connection| stack::device_settings(connection, seen))
    }

    /// Writes a change the host's platform made to its displays.
    pub fn change_displays(&self, change: DisplayChange) -> Answer<()> {
        self.ask(|connection| stack::change_displays(connection, change))
    }

    /// Writes the theme the person chose, none for the system's.
    pub fn set_theme(&self, theme: Option<ThemeKind>) -> Answer<()> {
        self.ask(|connection| stack::set_theme(connection, theme))
    }

    /// Writes whether fingers draw on canvases on this device.
    pub fn set_canvas_touch(&self, touch: CanvasTouch) -> Answer<()> {
        self.ask(|connection| stack::set_canvas_touch(connection, touch))
    }

    /// Tells the stack what happened to the app (`Lifecycle`), as its host told the root.
    pub fn lifecycle(&self, change: be_wasm_host_types::Lifecycle) -> Answer<()> {
        self.ask(|connection| stack::lifecycle(connection, change))
    }

    /// The catalog of the apps staged on this device, once it differs from the generation
    /// `seen`, to which the root adds its host's program editors.
    pub fn block_types(&self, seen: u64) -> Answer<BlockCatalog> {
        self.ask(|connection| stack::block_types(connection, seen))
    }

    /// Opens `block` as the session's editor would.
    pub fn open_block(&self, block: be_wasm_stack_api::OpenableBlock) -> Answer<()> {
        self.ask(|connection| stack::open_block(connection, block))
    }

    /// Writes the next chunk of a file dropped on an editor of `block` into a part of the block
    /// (`stack.store-dropped`), answered once sealed, the `last` with the part.
    pub fn store_dropped(
        &self,
        block: be_wasm_ops::ids::BlockId,
        writer: u64,
        chunk: Vec<u8>,
        last: bool,
    ) -> Answer<Result<Option<Vec<u8>>, String>> {
        self.ask(|connection| stack::store_dropped(connection, block, writer, chunk, last))
    }

    /// How the block `block`, placed as a preview by an editor in the root's `placer` instance,
    /// is shown: from its kept thumbnail (offered to `placer` as `image`), or with none kept. Through the instance, the stack reads it and the host offers its picture.
    pub fn thumbnail(
        &self,
        placer: u64,
        block: be_wasm_ops::ids::BlockId,
        image: u64,
        light: bool,
    ) -> Answer<Result<ThumbnailAnswer, String>> {
        let read = self.ask(|connection| stack::thumbnail(connection, block, light));
        Box::pin(async move {
            let be_wasm_stack_api::ThumbnailRead { head, source, kept } = match read.await? {
                Ok(read) => read,
                Err(why) => return Ok(Err(why)),
            };
            let kept = match kept {
                Some(kept) => hosted(host::offer_png(placer, image, kept.picture))
                    .await?
                    .map(|size| KeptThumbnail {
                        width: size.width,
                        height: size.height,
                        current: kept.current,
                        app: kept.app,
                        light: kept.light,
                        given: kept.given,
                        intrinsic: kept.intrinsic,
                        empty: kept.empty,
                    }),
                None => None,
            };
            Ok(Ok(ThumbnailAnswer { head, source, kept }))
        })
    }

    /// What a picture that `editors` drew, with pictures in it that show `shown`, may show of other
    /// blocks.
    pub fn given(
        &self,
        editors: Vec<be_wasm_stack_api::OpenedIn>,
        shown: Vec<Given>,
    ) -> Answer<Result<Vec<Given>, String>> {
        self.ask(|connection| stack::given(connection, editors, shown))
    }

    /// Offers what a render painted to its placer as `image`, and keeps it as its block's thumbnail
    /// if it is one: the host reads the picture back for that, and the stack keeps it, which the
    /// picture shows without waiting for. Answers what it may show of other blocks, asked for once the
    /// host has it, so that no frame painted since shows more. The placer holds it from when the host
    /// has it until no child names it (`pictures::kept`), which is at once for one whose place went.
    pub fn keep_picture(&self, keep: Keep, image: u64) -> Answer<Result<Vec<Given>, String>> {
        let stack = self.clone();
        let Keep {
            placer,
            instance,
            surface,
            thumbnail,
            editors,
            shown,
        } = keep;
        Box::pin(async move {
            let (size, png) = match &thumbnail {
                Some(Drawn { width, height, .. }) => {
                    let kept =
                        host::keep_picture(placer, instance, surface, *width, *height, image);
                    match hosted(kept).await? {
                        Ok(kept) => {
                            let (width, height) = (kept.width, kept.height);
                            (PictureSize { width, height }, Some(kept.picture))
                        }
                        Err(why) => return Ok(Err(why)),
                    }
                }
                None => {
                    match hosted(host::offer_picture(instance, surface, placer, image)).await? {
                        Some(size) => (size, None),
                        None => return Ok(Err("it shows nothing".to_owned())),
                    }
                }
            };
            crate::children::picture_kept(placer, image, size.width, size.height);
            let given = match stack.given(editors, shown).await? {
                Ok(given) => given,
                Err(why) => return Ok(Err(why)),
            };
            if let Some((thumbnail, picture)) = thumbnail.zip(png) {
                let drawn = be_wasm_stack_api::DrawnThumbnail {
                    app: thumbnail.app,
                    source: thumbnail.source,
                    given: given.clone(),
                    light: thumbnail.light,
                    width: size.width,
                    height: size.height,
                    intrinsic: thumbnail.intrinsic,
                    empty: thumbnail.empty,
                };
                let block = thumbnail.block;
                let written = stack
                    .ask(|connection| stack::keep_thumbnail(connection, block, drawn, picture));
                be_wasm_ops::guest::spawn(async move {
                    let _ = written.await;
                });
            }
            Ok(Ok(given))
        })
    }

    /// The names of `blocks`, in their order, as the stack's graph holds them.
    pub fn block_names(
        &self,
        blocks: Vec<be_wasm_ops::ids::BlockId>,
    ) -> Answer<Vec<Option<String>>> {
        self.ask(|connection| stack::block_names(connection, blocks))
    }

    /// Does what the person asked.
    pub fn ask_core(&self, command: CoreCommand) -> Answer<()> {
        self.ask(|connection| stack::ask_core(connection, command))
    }

    /// Makes the secret `command` asks for: dropping the answer before it comes cancels it.
    pub fn make_secret(&self, command: SecretCommand) -> Answer<Option<CoreSecret>> {
        self.ask(|connection| stack::make_secret(connection, command))
    }

    /// The op of its instance, which a grant it serves names.
    pub(crate) fn instance(&self) -> u64 {
        self.0.instance.op()
    }

    /// The editor that shows `shown`, or why none does, once the stack took the call `after`.
    pub fn editor_of(
        &self,
        shown: Shown,
        after: Option<PlacedAfter>,
    ) -> Answer<Result<EditorApp, String>> {
        self.ask(|connection| stack::editor_of(connection, shown, after))
    }

    /// Opens `shown`'s editor in the app the root spawned as `instance`, served by the grant
    /// `grant`.
    pub fn open_editor(
        &self,
        instance: u64,
        shown: Shown,
        preview: bool,
        grant: String,
    ) -> Answer<Result<OpenedEditor, String>> {
        self.ask(|connection| stack::open_editor(connection, instance, shown, preview, grant))
    }

    pub fn tell_shell(&self, instance: u64, editor: u64, messages: Vec<u8>) -> Answer<()> {
        self.ask(|connection| stack::tell_shell(connection, instance, editor, messages))
    }

    pub fn report_editor(&self, instance: u64, editor: u64, state: Vec<u8>) -> Answer<()> {
        self.ask(|connection| stack::report_editor(connection, instance, editor, state))
    }

    /// The heads of the blocks the root shows as previews, once they differ from the generation
    /// `seen`.
    pub fn previewed_heads(&self, seen: u64) -> Answer<PreviewedHeads> {
        self.ask(|connection| stack::previewed_heads(connection, seen))
    }

    /// What the editors the stack serves asked to close (`EditorAsks`), once it differs from the
    /// generation `seen`.
    pub fn editor_asks(&self, seen: u64) -> Answer<EditorAsks> {
        self.ask(|connection| stack::editor_asks(connection, seen))
    }

    /// Tells the stack that the root's apps put away what they held as it counted `leaves`
    /// (`EditorAsks`), all of which it took in.
    pub fn put_away(&self, leaves: u64) -> Answer<()> {
        self.ask(|connection| stack::put_away(connection, leaves))
    }

    /// The editors the stack wants run with no view, once they differ from the generation
    /// `seen`.
    pub fn headless(&self, seen: u64) -> Answer<be_wasm_stack_api::HeadlessEditors> {
        self.ask(|connection| stack::headless(connection, seen))
    }

    /// Opens the headless editor `key` in the app the root spawned as `instance`, served by the
    /// grant `grant`.
    pub fn open_headless(
        &self,
        instance: u64,
        key: u64,
        grant: String,
    ) -> Answer<Result<OpenedEditor, String>> {
        self.ask(|connection| stack::open_headless(connection, instance, key, grant))
    }

    /// Tells the stack the headless editor `key` failed, for `why`.
    pub fn headless_failed(&self, key: u64, why: String) -> Answer<()> {
        self.ask(|connection| stack::headless_failed(connection, key, why))
    }

    pub fn show_children(
        &self,
        instance: u64,
        editor: u64,
        view: u64,
        children: Vec<ShownChild>,
    ) -> Answer<()> {
        self.ask(|connection| stack::show_children(connection, instance, editor, view, children))
    }

    /// The ids by which the editor `to` knows the blocks the editor `from` knows as `blocks`.
    pub fn known_as(
        &self,
        blocks: Vec<BlockId>,
        from: (u64, u64),
        to: (u64, u64),
    ) -> Answer<Vec<BlockId>> {
        self.ask(|connection| stack::known_as(connection, blocks, from, to))
    }

    pub fn show_panel(&self, instance: u64, editor: u64, panel: Vec<u8>) -> Answer<()> {
        self.ask(|connection| stack::show_panel(connection, instance, editor, panel))
    }
}

/// A block's kept thumbnail, offered to a placer (projects/be3/guides/blocks/host.md, "Thumbnails").
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeptThumbnail {
    pub width: u32,
    pub height: u32,
    /// Whether it shows the block's content as its head holds it now: one that does not is shown
    /// while a new one is drawn.
    pub current: bool,
    /// The manifest id of the app whose editor drew it: one drawn by another than the block's
    /// editor now is drawn again.
    pub app: String,
    /// Whether it was drawn in a light theme.
    pub light: bool,
    /// What it may show of other blocks.
    pub given: Vec<be_wasm_stack_api::Given>,
    /// How large its block wants to be shown, if it says.
    pub intrinsic: Option<be_wasm_stack_api::IntrinsicSize>,
    /// Whether it shows nothing, as its block has nothing to picture.
    pub empty: bool,
}

/// How a block placed as a preview is shown (`Stack::thumbnail`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ThumbnailAnswer {
    /// The block's head it was read at (`Stack::previewed_heads`).
    pub head: Vec<u8>,
    /// The content that head holds (a thumbnail's `source`), which a picture drawn from here on
    /// shows at least: empty for a block with none.
    pub source: Vec<u8>,
    /// Its thumbnail, if it has one this account may read, offered to the placer's app as the
    /// image the root named.
    pub kept: Option<KeptThumbnail>,
}

/// What the stack's instance starts with (`be3:stack`'s `start`) on the device the host runs on
/// (`host.device`), with the apps staged and the build (`staged::read`), opening `dev_workspace`.
pub fn start_config(
    device: be_wasm_root_api::Device,
    dev_workspace: Option<be_wasm_stack_api::DevWorkspace>,
    background: bool,
) -> be_wasm_stack_api::StartConfig {
    let (apps, build) = crate::staged::told();
    be_wasm_stack_api::StartConfig {
        dev_workspace,
        device: match device.class {
            be_wasm_root_api::DeviceClass::Desktop => be_wasm_stack_api::DeviceClass::Desktop,
            be_wasm_root_api::DeviceClass::Phone => be_wasm_stack_api::DeviceClass::Phone,
            be_wasm_root_api::DeviceClass::Tablet => be_wasm_stack_api::DeviceClass::Tablet,
            be_wasm_root_api::DeviceClass::EpaperTablet => {
                be_wasm_stack_api::DeviceClass::EpaperTablet
            }
        },
        desktop: device.desktop,
        device_name: device.name,
        background,
        apps,
        build,
    }
}

/// Relays what the host's platform asks of the block stack for this device's pushes
/// (`host.push-asks`: the web page's subscription, Android's distributor, a push received) for
/// the root's life, each to the stack's instance the root reaches, answering the host as the
/// instance answers (`host.answer-push`): one that comes before the root reaches an instance
/// waits until it does (a root run without a UI is handed its asks as it starts). Called once,
/// at start.
pub fn relay_push() {
    be_wasm_ops::guest::spawn(async move {
        while let Ok(asks) = host::push_asks().await {
            for ask in asks {
                be_wasm_ops::guest::spawn(async move {
                    until_in_step(|_| reach().is_some()).await;
                    let answer = match reach() {
                        Some(stack) => push(&stack, ask.ask).await,
                        None => unreachable!("the root reaches an instance once it reached one"),
                    };
                    // A host that stopped hears nothing more.
                    let _ = host::answer_push(ask.id, answer).await;
                });
            }
        }
    });
}

/// Tells the host when its platform should do something of its pushes (`host.sync-push`), for
/// the root's life, as the stack's instance it reaches says: register its subscription again
/// once the instance connects (it opened an organization, or came back online), and drop it
/// once the instance keeps no account. Called once, at start.
pub fn relay_push_sync() {
    use be_wasm_root_api::PushSync;
    let tell = |sync: PushSync| {
        be_wasm_ops::guest::spawn(async move {
            let _ = host::sync_push(sync).await;
        });
    };
    let (mut accounts, mut connected) = (None, false);
    follow(
        |stack, seen| Some(stack.core(seen)),
        |core| core.generation,
        move |heard| match heard {
            Heard::Reached(_) => (accounts, connected) = (None, false),
            Heard::Said(core) => {
                if core.connected && !connected {
                    tell(PushSync::Subscribe);
                }
                connected = core.connected;
                let keeps = !core.accounts.is_empty();
                if accounts == Some(true) && !keeps {
                    tell(PushSync::Unsubscribe);
                }
                accounts = Some(keeps);
            }
            Heard::Failed(_) => {}
        },
    )
    .detach();
}

/// The organization and block a notification the root showed opens: its `opens`, the two ids
/// one after the other.
fn pressed_block(opens: &[u8]) -> Option<(Uuid, Uuid)> {
    let (organization, block) = opens.split_first_chunk::<16>()?;
    Some((
        Uuid::from_bytes(*organization),
        Uuid::from_slice(block).ok()?,
    ))
}

/// How the stack's instance `stack` answers a push ask of the host's.
async fn push(stack: &Stack, ask: be_wasm_root_api::PushAskKind) -> be_wasm_root_api::PushAnswer {
    use be_wasm_root_api::{PushAnswer, PushAskKind};
    let flat = |answer: Result<Result<(), String>, String>| answer.and_then(|done| done);
    match ask {
        PushAskKind::Key => PushAnswer::Key(stack.ask(stack::push_key).await.and_then(|key| key)),
        PushAskKind::Register(endpoint) => PushAnswer::Done(flat(
            stack
                .ask(|connection| stack::register_push(connection, endpoint))
                .await,
        )),
        PushAskKind::Unregister(address) => PushAnswer::Done(flat(
            stack
                .ask(|connection| stack::unregister_push(connection, address))
                .await,
        )),
        PushAskKind::Address(address) => PushAnswer::Done(flat(
            stack
                .ask(|connection| stack::set_push_address(connection, address))
                .await,
        )),
        PushAskKind::Pressed(opens) => {
            let Some((organization, block)) = pressed_block(&opens) else {
                return PushAnswer::Done(Err("not a notification this root showed".to_owned()));
            };
            PushAnswer::Done(flat(
                stack
                    .ask(|connection| stack::open_pushed(connection, organization, block))
                    .await,
            ))
        }
        PushAskKind::Open(push) => PushAnswer::Shown(
            stack
                .ask(|connection| stack::open_push(connection, push))
                .await
                .and_then(|opened| opened)
                .map(|shown| {
                    shown.map(|shown| be_wasm_root_api::ShownNotification {
                        title: shown.title,
                        body: shown.body,
                        opens: [shown.organization.into_bytes(), shown.block.into_bytes()].concat(),
                    })
                }),
        ),
    }
}

/// Relays what happened to the app (`host.lifecycle`: backgrounded, back in the foreground, a
/// hurried frame) for the root's life, each to the stack the root reaches when it comes
/// (`lifecycle`), as the host tells its own, and the apps as it goes to the background. Called
/// once, at start.
pub fn relay_lifecycle() {
    be_wasm_ops::guest::spawn(async move {
        let away = Away::default();
        while let Ok(changes) = host::lifecycle().await {
            for change in changes {
                let told = told(change);
                match change {
                    be_wasm_host_types::Lifecycle::Background => {
                        let mut apps = None;
                        let more = async move || {
                            let more = apps.get_or_insert_with(crate::children::leave).more();
                            let more = more.await;
                            if let Some(stack) = reach() {
                                stack.taken_in().await;
                            }
                            more
                        };
                        let went = away.went(told, more, move || self::told(change));
                        be_wasm_ops::guest::spawn(async move {
                            if went.await {
                                let _ = host::left().await;
                            }
                        });
                    }
                    be_wasm_host_types::Lifecycle::Foreground => {
                        away.turn();
                        let _ = told.await;
                    }
                    _ => {
                        let _ = told.await;
                    }
                }
            }
        }
    });
}

/// Which time the app is away, counted as it goes to the background and as it comes back.
#[derive(Default)]
struct Away(Rc<Cell<u64>>);

impl Away {
    /// It went to the background or came back.
    fn turn(&self) -> u64 {
        self.0.set(self.0.get() + 1);
        self.0.get()
    }

    /// Has the stack hear that the app went to the background (`told`), so it saves what it has
    /// at once however long an app takes, and again (`tell`) each time more of the apps' last
    /// edits reached it (`more`, until that says no more come), to save those too: not once the
    /// app came back meanwhile, which the stack must not take for away. The apps are asked at
    /// once too, however long the stack takes. Answers once it is all done, and whether the app
    /// is still away.
    fn went<T, M: AsyncFnMut() -> bool, F: Fn() -> Answer<T>>(
        &self,
        told: Answer<T>,
        mut more: M,
        tell: F,
    ) -> impl Future<Output = bool> + use<T, M, F> {
        let away = self.turn();
        let now = Rc::clone(&self.0);
        async move {
            let mut told = Some(told);
            let mut apps = pin!(async {
                while more().await && now.get() == away {
                    let _ = tell().await;
                }
            });
            let mut asked = false;
            poll_fn(|context| {
                if told
                    .as_mut()
                    .is_some_and(|told| told.as_mut().poll(context).is_ready())
                {
                    told = None;
                }
                asked = asked || apps.as_mut().poll(context).is_ready();
                match asked && told.is_none() {
                    true => Poll::Ready(()),
                    false => Poll::Pending,
                }
            })
            .await;
            now.get() == away
        }
    }
}

/// Tells the stack `change`.
pub(crate) fn told(change: be_wasm_host_types::Lifecycle) -> Answer<()> {
    // A stack reached later hears a hurried stretch already under way, and what the host
    // last told of the device.
    TOLD.with_borrow_mut(|told| told.hear(change));
    // An instance gone hears nothing more; the next one reached hears what comes.
    reached(|stack| stack.lifecycle(change))
}

/// Answers `be3:root`'s `status.in-step`, which every root built on be-sdk-root exports: how the
/// stack's instance the root reaches stands (`Stack::in_step`), once
/// it differs from the generation `seen`, the root's own counting, as a watch answers. One task
/// relays it, starting its watch afresh as the root reaches another stack; an instance that cannot
/// say is busy saying why, so drive waits rather than taking it as idle. A call let go of
/// unanswered ends the relay, so the stack counts nothing no one asks for.
pub fn in_step(seen: u64) -> Pin<Box<dyn Future<Output = InStep>>> {
    if IN_STEP.with_borrow(|relay| relay.following.is_none()) {
        let following = relay_in_step();
        IN_STEP.with_borrow_mut(|relay| relay.following = Some(following));
    }
    let asked = AskedInStep;
    Box::pin(async move {
        until_in_step(move |relay| {
            relay
                .value
                .as_ref()
                .is_some_and(|value| value.generation != seen)
        })
        .await;
        std::mem::forget(asked);
        IN_STEP.with_borrow(|relay| relay.value.clone().unwrap_or_default())
    })
}

/// A call of `in_step` unanswered: let go of so, no one asks, and the relay ends.
struct AskedInStep;

impl Drop for AskedInStep {
    fn drop(&mut self) {
        let following = IN_STEP.with_borrow_mut(|relay| {
            relay.value = None;
            relay.following.take()
        });
        drop(following);
    }
}

/// What `in_step` relays, and which stack the root reaches.
#[derive(Default)]
struct InStepRelay {
    /// What it answers, in the root's own generations.
    value: Option<InStep>,
    /// The watch it relays, while it is asked.
    following: Option<Following>,
    /// Counts each change of the reach, which starts the relay's watch, and `relay_editor_asks`'s,
    /// afresh.
    reach_epoch: u64,
    /// What the stack last said, which `value` is made of.
    said: InStep,
    /// The apps that stopped, and why (`note_stop`).
    stopped: Vec<String>,
    /// What waits on it to change.
    wakers: Vec<Waker>,
}

/// Has drive's `running` say, as `stopped`, that an app stopped, each once.
pub(crate) fn note_stop(stopped: String) {
    change_in_step(|relay| {
        if !relay.stopped.contains(&stopped) {
            relay.stopped.push(stopped);
            if relay.value.is_some() {
                relay.publish();
            }
        }
    });
}

thread_local! {
    static IN_STEP: RefCell<InStepRelay> = RefCell::default();
}

/// Changes the relay with `change`, waking what waits on it.
fn change_in_step(change: impl FnOnce(&mut InStepRelay)) {
    let wakers = IN_STEP.with_borrow_mut(|relay| {
        change(relay);
        std::mem::take(&mut relay.wakers)
    });
    for waker in wakers {
        waker.wake();
    }
}

/// Waits until `done` holds of the relay.
fn until_in_step(done: impl Fn(&InStepRelay) -> bool) -> impl Future<Output = ()> {
    poll_fn(move |context| {
        IN_STEP.with_borrow_mut(|relay| match done(relay) {
            true => Poll::Ready(()),
            false => {
                relay.wakers.push(context.waker().clone());
                Poll::Pending
            }
        })
    })
}

/// Takes in what the stack the root reaches said.
fn publish_in_step(said: InStep) {
    change_in_step(|relay| {
        relay.said = said;
        relay.publish();
    });
}

impl InStepRelay {
    /// Makes its value of what the stack said and the apps that stopped, counting a change in the
    /// root's generations.
    fn publish(&mut self) {
        let generation = self.value.as_ref().map_or(0, |value| value.generation);
        let said = InStep {
            generation,
            running: [&self.said.running[..], &self.stopped].concat(),
            ..self.said.clone()
        };
        if self.value.as_ref() != Some(&said) {
            self.value = Some(InStep {
                generation: generation + 1,
                ..said
            });
        }
    }
}

/// Watches what drive waits on of the stack's instance the root reaches, publishing each change
/// (`follow`): out of step while it reaches no instance yet.
fn relay_in_step() -> Following {
    follow(
        |stack, seen| Some(stack.ask(|connection| stack::in_step(connection, seen))),
        |said| said.generation,
        |heard| match heard {
            Heard::Reached(None) => publish_in_step(InStep {
                unsynced: vec!["the root reaches no block stack yet".to_owned()],
                ..InStep::default()
            }),
            // Reached, it is busy and out of step until it first says, rather than taken to be
            // the stack the root reached before.
            Heard::Reached(Some(_)) => publish_in_step(unknown_in_step(
                "the block stack's instance has yet to say whether it is busy",
                "the block stack's instance has yet to say whether it is in step",
            )),
            Heard::Said(said) => publish_in_step(said),
            Heard::Failed(why) => publish_in_step(unknown_in_step(
                &format!("the block stack's instance did not say whether it is busy: {why}"),
                &format!("the block stack's instance did not say whether it is in step: {why}"),
            )),
        },
    )
}

/// What drive waits on of an instance that has not said, or could not: busy and out of step
/// for `busy` and `unsynced`.
fn unknown_in_step(busy: &str, unsynced: &str) -> InStep {
    InStep {
        generation: 0,
        busy: vec![busy.to_owned()],
        unsynced: vec![unsynced.to_owned()],
        on_server: false,
        offline: false,
        running: Vec::new(),
    }
}

/// What a watch `follow` follows heard of the stack the root reaches.
pub enum Heard<T> {
    /// The root reaches this instance from now on, or none yet: what was heard of the last is
    /// over.
    Reached(Option<Stack>),
    /// The watch's value, once it differs from the last heard.
    Said(T),
    /// The stack did not answer, and is not asked again until the root reaches another.
    Failed(String),
}

/// A watch `follow` follows, until it is dropped, or for the root's life once `detach`ed.
#[must_use = "a watch followed ends as its handle is dropped: detach it to follow it for the root's life"]
pub struct Following(Rc<Ending>);

/// Whether a followed watch's handle went, and the task following it, woken as it goes.
#[derive(Default)]
struct Ending {
    ended: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

impl Following {
    /// Follows it for the root's life.
    pub fn detach(self) {
        std::mem::forget(self);
    }
}

impl Drop for Following {
    fn drop(&mut self) {
        self.0.ended.set(true);
        if let Some(waker) = self.0.waker.take() {
            waker.wake();
        }
    }
}

/// Follows a watch of the stack the root reaches until the handle it answers is dropped:
/// `ask` asks it for the value once it differs from the generation `seen` (none where the stack
/// has no such watch), `generation` reads a value's, and `heard` hears each, and each stack
/// reached. It starts afresh, from generation 0, as the root reaches another instance
/// (`InStepRelay::reach_epoch`), waiting while it reaches none, so an answer of an instance no
/// longer reached is never heard.
pub fn follow<T: 'static>(
    ask: impl Fn(&Stack, u64) -> Option<Answer<T>> + 'static,
    generation: impl Fn(&T) -> u64 + 'static,
    mut heard: impl FnMut(Heard<T>) + 'static,
) -> Following {
    let ending = Rc::new(Ending::default());
    let ends = Rc::clone(&ending);
    be_wasm_ops::guest::spawn(async move {
        let following = async move {
            loop {
                let (reach, epoch) = IN_STEP.with_borrow(|relay| (reach(), relay.reach_epoch));
                let changed = move || until_in_step(move |relay| relay.reach_epoch != epoch);
                heard(Heard::Reached(reach.clone()));
                let Some(reach) = reach else {
                    changed().await;
                    continue;
                };
                let mut seen = 0;
                loop {
                    let Some(mut asked) = ask(&reach, seen) else {
                        changed().await;
                        break;
                    };
                    let mut moved = Box::pin(changed());
                    let said = poll_fn(|context| {
                        // A reach changed meanwhile wins, so the old stack's answer is not heard.
                        if moved.as_mut().poll(context).is_ready() {
                            return Poll::Ready(None);
                        }
                        asked.as_mut().poll(context).map(Some)
                    })
                    .await;
                    match said {
                        Some(Ok(value)) => {
                            seen = generation(&value);
                            heard(Heard::Said(value));
                        }
                        Some(Err(why)) => {
                            heard(Heard::Failed(why));
                            changed().await;
                            break;
                        }
                        None => break,
                    }
                }
            }
        };
        let mut following = std::pin::pin!(following);
        // Its handle dropped ends it, and with it the call it waits on.
        poll_fn(|context| {
            if ends.ended.get() {
                return Poll::Ready(());
            }
            *ends.waker.borrow_mut() = Some(context.waker().clone());
            following.as_mut().poll(context)
        })
        .await;
    });
    Following(ending)
}

/// Follows the heads of the blocks the root shows as previews (`Stack::previewed_heads`), for
/// its life: `wake` runs once they moved, so the next settle asks again for the thumbnails read
/// at others (`children::thumbnails`), and once the stack connects, for those whose content had
/// not come.
pub fn relay_previewed_heads(wake: impl Fn() + 'static) {
    let wake = Rc::new(wake);
    let connected = Rc::clone(&wake);
    follow(
        |stack, seen| Some(stack.core(seen)),
        |core| core.generation,
        move |heard| {
            let now = matches!(heard, Heard::Said(core) if core.connected);
            if crate::children::thumbnails::connected(now) {
                connected();
            }
        },
    )
    .detach();
    follow(
        |reach, seen| Some(reach.previewed_heads(seen)),
        |heads| heads.generation,
        move |heard| {
            if let Heard::Said(heads) = heard {
                crate::children::thumbnails::previewed_at(heads);
                wake();
            }
        },
    )
    .detach();
}

/// Does what the editors of the stack the root reaches asked to close (`Stack::editor_asks`), for
/// the root's life: `session` each time the session's editor closed itself, which closes the
/// host as the root's own Close does, and `let_go` for each editor the shell or a placer closed,
/// whose place the root lets go of. It stops each app that broke the app protocol, and has every
/// app put away what it holds before the stack stops for another account or organization. It
/// starts afresh as the root reaches another stack, whose count of the session's closes starts
/// where it is.
pub fn relay_editor_asks(session: impl Fn() + 'static, let_go: impl Fn(u64, u64) + 'static) {
    let mut session_closes = None;
    let mut leaves = 0;
    follow(
        |reach, seen| Some(reach.editor_asks(seen)),
        |closing| closing.generation,
        move |heard| match heard {
            Heard::Reached(_) => {
                session_closes = None;
                leaves = 0;
                // The stack reached afresh has said nothing of its shell's layout yet.
                crate::embedded::set_phone(false);
            }
            Heard::Said(closing) => {
                if session_closes.is_some_and(|before| closing.session_closes > before) {
                    session();
                }
                session_closes = Some(closing.session_closes);
                crate::embedded::set_phone(closing.phone_layout);
                if closing.leaves > leaves {
                    leaves = closing.leaves;
                    let mut apps = crate::children::leaving();
                    be_wasm_ops::guest::spawn(async move {
                        while apps.more().await {}
                        if let Some(stack) = reach() {
                            stack.taken_in().await;
                        }
                        let _ = reached(|stack| stack.put_away(leaves)).await;
                    });
                }
                for app in closing.broken {
                    crate::embedded::broke(app.instance, &app.why);
                }
                for editor in closing.editors {
                    let_go(editor.instance, editor.editor);
                }
            }
            Heard::Failed(_) => {}
        },
    )
    .detach();
}
