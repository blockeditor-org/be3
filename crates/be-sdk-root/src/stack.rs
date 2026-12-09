//! The block stack's instance, which a root spawns with its grants and talks `be3:stack` to
//! (plans/host_as_platform_adapter.md, The block stack): a staged app whose manifest says `"stack": true`
//! (crates/be-host-stack-instance), granted a directory of its own (`STACK_FILES`), timers, the
//! network and the sandbox, for its type modules. The root speaks to it as the host of its
//! calls: a connection of its own over the instance's frames.

use std::{
    cell::RefCell,
    collections::HashMap,
    future::{Future, poll_fn},
    pin::Pin,
    rc::{Rc, Weak},
    task::{Poll, Waker},
};

use be_wasm_ops::{Connection, Incoming, OpId, Outcome, Side, Ticket, wire::Decode};
use be_wasm_root_api::StackInStep;
use be_wasm_root_api::host::guest as host;
use be_wasm_sandbox_api::{
    guest::sandbox::Instance,
    sandbox::{Config, Grant, Source, StagedModule},
};
use be_wasm_stack_api::{
    BlockCatalog, CoreCommand, CoreSecret, CoreView, EditorApp, EditorAsks, HeldLayers, InStep,
    OpenedEditor, RelayedFrames, SavingState, SecretCommand, SettingsKind, SettingsWrite, Shown,
    ShownChild, ShownNotices, StartConfig, ViewSize, services::embed::Call as services_call,
    stack::embed as stack,
};

/// What the instance calls of its root (`be3:stack`'s `services`).
mod services {
    pub(super) use super::services_call as Call;
}

/// The directory the host keeps for the stack under its own, preopened to it as `/data`.
pub const STACK_FILES: &str = "stack";

/// The most bytes the stack's memory may hold.
const STACK_MEMORY: u64 = 2 << 30;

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
    async fn answer<T, S: Decode<T>>(self, ticket: Ticket<T, S>) -> Result<T, String> {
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

pub use be_wasm_stack_api::{STAGED_APP, STAGED_ENTRY};

impl Stack {
    /// Spawns the staged block stack's instance (`STAGED_APP`), as `spawn` does.
    pub fn spawn_staged() -> Self {
        Self::spawn(STAGED_APP, STAGED_ENTRY)
    }

    /// Spawns the staged app `app`'s module `module`, the block stack's instance, with its
    /// grants, hearing what it sends from then on.
    pub fn spawn(app: &str, module: &str) -> Self {
        let instance = Instance::new(
            Source::App(StagedModule {
                app: app.to_owned(),
                module: module.to_owned(),
            }),
            Config {
                name: app.to_owned(),
                memory_limit: STACK_MEMORY,
                grants: vec![
                    Grant::Files(STACK_FILES.to_owned()),
                    Grant::Timers,
                    Grant::Net,
                    Grant::Sandbox,
                ],
            },
        );
        let stack = Self(Rc::new(Spoken {
            instance,
            connection: RefCell::new(Connection::new(Side::Host)),
            calls: RefCell::default(),
            failure: RefCell::default(),
            stopping: RefCell::default(),
            desk: Rc::default(),
        }));
        stack.listen();
        stack
    }

    /// Starts its stack for `config` (`be3:stack`'s `start`).
    pub fn start(&self, config: StartConfig) -> Answer<()> {
        self.ask(|connection| stack::start(connection, config))
    }

    /// Stops its stack, answering once what its open blocks held is kept, so the root may let
    /// it go.
    pub fn stop(&self) -> Answer<()> {
        self.ask(stack::stop)
    }

    /// Why it stopped, if it did.
    pub fn failure(&self) -> Option<String> {
        self.0.failure.borrow().clone()
    }

    /// It, held without keeping it alive.
    pub fn downgrade(&self) -> WeakStack {
        WeakStack(Rc::downgrade(&self.0))
    }

    /// Starts the call `make` makes of it now, sent at once, so calls go out in the order they
    /// are made and an answer that comes before it is awaited is kept: its answer once awaited.
    /// Dropped unanswered, awaited or not, it is cancelled.
    fn ask<T: 'static, S: Decode<T> + 'static>(
        &self,
        make: impl FnOnce(&mut Connection) -> Ticket<T, S>,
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

    /// Starts the call `make` makes of it, its answer not waited for.
    fn tell<T, S>(&self, make: impl FnOnce(&mut Connection) -> Ticket<T, S>) {
        make(&mut self.0.connection.borrow_mut());
        self.send();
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
        let sent = self.0.instance.send(frames);
        let stack = Rc::downgrade(&self.0);
        be_wasm_ops::guest::spawn(async move {
            if let Err(error) = sent.await
                && let Some(stack) = stack.upgrade()
            {
                Self(stack).fail(format!("the sandbox answered {error:?}"));
            }
        });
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
    fn heard(&self, frames: Vec<Vec<u8>>) {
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
    /// at once, the app's staged data read (`host.read-data`), and the device's notifications turned on or off (`host.set-push-device`). Past `MAX_SERVICE_REQUESTS` waiting, a call is refused. An answer goes to the call
    /// that asked alone, by its op; one the instance stopped or let go of meanwhile is dropped.
    fn serve(&self, call: services::Call) {
        // A call naming an instance that does not run the app it says is refused: the root
        // serves the instance only the apps it opened editors in.
        let (instance, app) = match &call {
            services::Call::PickFile { instance, app, .. }
            | services::Call::SaveFile { instance, app, .. }
            | services::Call::OpenLink { instance, app, .. }
            | services::Call::Copy { instance, app, .. }
            | services::Call::ReadData { instance, app, .. }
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
                    filter,
                    reply,
                    ..
                } => {
                    let picked = host::pick_file(instance, filter).await;
                    Box::new(move |connection: &mut Connection| match picked {
                        Ok(picked) => reply.send(connection, &picked),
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
                    let opened = host::open_page(url, false).await;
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
                services::Call::ReadData {
                    instance,
                    path,
                    reply,
                    ..
                } => {
                    let read = host::read_data(instance, path).await;
                    Box::new(move |connection: &mut Connection| match read {
                        Ok(read) => reply.send(connection, &read),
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

/// Where the root reaches the block stack: its host, which serves the stack's calls on
/// `be3:root` until the root spawns the stack itself, or the stack's instance the root spawned.
/// Two ways only until the root always spawns it (plans/host_as_platform_adapter.md, step 8),
/// which takes the host's way away. Each call starts as it is made, so calls go out in the
/// order they are made whichever way they go.
#[derive(Clone, Default)]
pub enum Reach {
    #[default]
    Host,
    Instance(Stack),
}

thread_local! {
    static REACH: RefCell<Reach> = RefCell::default();
    /// Whether a hurried stretch is under way, as the host last told (`relay_lifecycle`).
    static HURRIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// What the host last told of the device (`Lifecycle::Rest`, `Lifecycle::PushDevice`,
    /// `Lifecycle::SavesHeld`), which
    /// an instance reached later hears too.
    static DEVICE: RefCell<Vec<be_wasm_stack_api::Lifecycle>> = const { RefCell::new(Vec::new()) };
}

/// Where the root reaches the block stack now: its host until `reach_through` says otherwise.
pub fn reach() -> Reach {
    REACH.with_borrow(Clone::clone)
}

/// Reaches the block stack through `reach` from now on: set before anything asks the stack,
/// since what was asked already stays with the way it went, and set again for an instance
/// spawned in place of one, whose watches the root then starts afresh (`relay_settings`). The
/// instance reached before is let go of: every call of it waiting, and every call after, fails
/// as though it stopped, so the watches of it end and let go of it, and it is dropped once the
/// root lets go of its own handles.
pub fn reach_through(reach: Reach) {
    let before = REACH.replace(reach.clone());
    crate::embedded::hear_catalog_through(reach.clone());
    crate::headless::hear_through(reach);
    // What drive waits on is the new stack's from now on, and a hurried stretch under way is
    // the new instance's too.
    change_in_step(|relay| relay.reach_epoch += 1);
    let mut heard = DEVICE.with_borrow(Clone::clone);
    if HURRIED.get() {
        heard.push(be_wasm_stack_api::Lifecycle::Hurried);
    }
    if !heard.is_empty() {
        let reached = self::reach();
        be_wasm_ops::guest::spawn(async move {
            for change in heard {
                let _ = reached.lifecycle(change).await;
            }
        });
    }
    if let Reach::Instance(before) = before
        && !reaches(&before)
    {
        before.fail("the root reaches the stack through another instance".to_owned());
    }
}

/// Whether the root reaches the stack the way `reach` does still: through its host, or the
/// same instance.
pub(crate) fn reaches_by(reach: &Reach) -> bool {
    match reach {
        Reach::Host => matches!(self::reach(), Reach::Host),
        Reach::Instance(stack) => reaches(stack),
    }
}

/// Whether the root reaches the stack through the instance `stack` still, not another spawned
/// in its place: a watch of an instance ends once it does not.
pub fn reaches(stack: &Stack) -> bool {
    matches!(reach(), Reach::Instance(now) if Rc::ptr_eq(&now.0, &stack.0))
}

/// A watch the host answers in its own calls instead (what the stack shows the person, in its
/// `host-view`; the stack's notices, among its own; the sign-in pages it opens itself), which
/// through it never answers.
fn answered_by_the_host<T: 'static>() -> Answer<T> {
    Box::pin(std::future::pending())
}

/// The host's answer to a call it started, a call it could not answer being why.
fn hosted<T, E: std::fmt::Debug>(call: impl Future<Output = Result<T, E>> + 'static) -> Answer<T> {
    Box::pin(async move { call.await.map_err(|error| format!("{error:?}")) })
}

/// What a render asks to keep as its block's thumbnail: what `surface` of the root's `instance`
/// shows, drawn by `app` from `source`, offered to the root's `placer` instance.
pub struct Keep {
    pub placer: u64,
    pub instance: u64,
    pub surface: u32,
    /// The pixels at the surface's top left the preview was painted in.
    pub width: u32,
    pub height: u32,
    pub block: be_wasm_ops::ids::BlockId,
    pub app: String,
    pub source: Vec<u8>,
}

impl Reach {
    /// Whether the person's changes are saved, once it differs from the generation `seen`.
    pub fn saving(&self, seen: u64) -> Answer<SavingState> {
        match self {
            Self::Host => hosted(host::saving(seen)),
            Self::Instance(stack) => stack.ask(|connection| stack::saving(connection, seen)),
        }
    }

    /// What the stack shows the person, once it differs from the generation `seen`: the stack's
    /// own view, which the root shows in place of its host's `host-view.stack`. Through the
    /// host it never answers, the host-view carrying it.
    pub fn core(&self, seen: u64) -> Answer<CoreView> {
        match self {
            Self::Host => answered_by_the_host(),
            Self::Instance(stack) => stack.ask(|connection| stack::core(connection, seen)),
        }
    }

    /// The stack's notices, once they differ from those of the generation `seen`, which the root
    /// shows beside its host's own. Through the host it never answers: the host's notices are
    /// the stack's too.
    pub fn notices(&self, seen: u64) -> Answer<ShownNotices> {
        match self {
            Self::Host => answered_by_the_host(),
            Self::Instance(stack) => stack.ask(|connection| stack::notices(connection, seen)),
        }
    }

    /// The person dismissed the stack's notice `id` (`notices`), or did what it offered. Through
    /// the host there is none, its notices being the host's.
    pub fn dismiss_notice(&self, id: u64) -> Answer<()> {
        match self {
            Self::Host => Box::pin(async { Ok(()) }),
            Self::Instance(stack) => stack.ask(|connection| stack::dismiss_notice(connection, id)),
        }
    }

    /// The browser sign-in pages the stack asked to open since this was last answered, oldest
    /// first, once there are some, which the root opens through its host's `open-page` as
    /// sign-in pages. Through the host it never answers: the host opens them itself.
    pub fn sign_in_pages(&self) -> Answer<Vec<String>> {
        match self {
            Self::Host => answered_by_the_host(),
            Self::Instance(stack) => stack.ask(stack::sign_in_pages),
        }
    }

    /// `kind` as the stack holds it, once it differs from the generation `seen`, which the root
    /// hands its host to apply. Through the host it never answers: the host applies what it
    /// holds itself.
    pub fn held_settings(&self, kind: SettingsKind, seen: u64) -> Answer<HeldLayers> {
        match self {
            Self::Host => answered_by_the_host(),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::held_settings(connection, kind, seen))
            }
        }
    }

    /// Writes the host's `writes` to `kind`'s layers, or says why the stack refused them.
    /// Through the host there is nothing to write: it writes its settings itself, so none is
    /// handed to the root, and one that were would be refused.
    pub fn write_settings(
        &self,
        kind: SettingsKind,
        writes: Vec<SettingsWrite>,
    ) -> Answer<Result<(), String>> {
        match self {
            // The host writes its settings itself, and hands none to write.
            Self::Host => Box::pin(async { Err("the host writes its settings itself".to_owned()) }),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::write_settings(connection, kind, writes))
            }
        }
    }

    /// Tells the stack what happened to the app (`Lifecycle`), as its host told the root.
    pub fn lifecycle(&self, change: be_wasm_stack_api::Lifecycle) -> Answer<()> {
        match self {
            // The host tells its own stack itself.
            Self::Host => Box::pin(async { Ok(()) }),
            Self::Instance(stack) => stack.ask(|connection| stack::lifecycle(connection, change)),
        }
    }

    /// The catalog of the apps staged on this device, once it differs from the generation
    /// `seen`, to which the root adds its host's program editors.
    pub fn block_types(&self, seen: u64) -> Answer<BlockCatalog> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => hosted(host::block_types(seen)),
            Self::Instance(stack) => stack.ask(|connection| stack::block_types(connection, seen)),
        }
    }

    /// The blocks quick open offers for `text`, once the stack's search index answered it.
    pub fn find_blocks(&self, text: String) -> Answer<Vec<be_wasm_stack_api::OpenableBlock>> {
        match self {
            Self::Host => hosted(host::find_blocks(text)),
            Self::Instance(stack) => stack.ask(|connection| stack::find_blocks(connection, text)),
        }
    }

    /// Opens `block` as the editor `opener` names asked to, or as the session's editor would for
    /// none.
    pub fn open_block(
        &self,
        opener: Option<be_wasm_stack_api::OpenedIn>,
        block: be_wasm_stack_api::OpenableBlock,
    ) -> Answer<()> {
        match self {
            Self::Host => hosted(host::open_block(opener, block)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::open_block(connection, opener, block))
            }
        }
    }

    /// Writes the next chunk of a file dropped on an editor of `block` into a part of the block
    /// (`stack.store-dropped`), answered once sealed, the `last` with the part. Only the
    /// stack's instance stores one: until the root spawns it, a drop lands nothing.
    pub fn store_dropped(
        &self,
        block: be_wasm_ops::ids::BlockId,
        writer: u64,
        chunk: Vec<u8>,
        last: bool,
    ) -> Answer<Result<Option<Vec<u8>>, String>> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => Box::pin(async {
                Ok(Err(
                    "a dropped file is stored only through the stack's instance".to_owned(),
                ))
            }),
            Self::Instance(stack) => stack.ask(|connection| {
                stack::store_dropped(connection, block, writer, chunk, last)
            }),
        }
    }

    /// How the block `block`, placed as a preview by an editor in the root's `placer` instance,
    /// is shown: drawn live, from its kept thumbnail (offered to `placer` as `image`), or with
    /// none kept. Through the instance, the stack reads it and the host offers its picture.
    pub fn thumbnail(
        &self,
        placer: u64,
        block: be_wasm_ops::ids::BlockId,
        image: u64,
    ) -> Answer<be_wasm_root_api::ThumbnailAnswer> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => hosted(host::thumbnail(placer, block, image)),
            Self::Instance(stack) => {
                let read = stack.ask(|connection| stack::thumbnail(connection, block));
                Box::pin(async move {
                    let read = read.await?;
                    hosted(host::offer_thumbnail(placer, image, read)).await
                })
            }
        }
    }

    /// Keeps as `keep.block`'s thumbnail what a render painted, offered to its placer as
    /// `image`. Through the instance, the host reads the picture back and offers it, and the
    /// stack keeps it, which the picture shows without waiting for.
    pub fn keep_thumbnail(
        &self,
        keep: Keep,
        image: u64,
    ) -> Answer<Result<be_wasm_root_api::KeptThumbnail, String>> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => hosted(host::keep_thumbnail(
                keep.placer,
                keep.instance,
                keep.surface,
                keep.width,
                keep.height,
                keep.block,
                keep.app,
                keep.source,
                image,
            )),
            Self::Instance(stack) => {
                let stack = stack.clone();
                let picture = hosted(host::keep_picture(
                    keep.placer,
                    keep.instance,
                    keep.surface,
                    keep.width,
                    keep.height,
                    image,
                ));
                Box::pin(async move {
                    let picture = match picture.await? {
                        Ok(picture) => picture,
                        Err(why) => return Ok(Err(why)),
                    };
                    let (width, height) = (picture.width, picture.height);
                    let written = stack.ask(|connection| {
                        stack::keep_thumbnail(
                            connection,
                            keep.block,
                            keep.app.clone(),
                            keep.source.clone(),
                            width,
                            height,
                            picture.picture,
                        )
                    });
                    be_wasm_ops::guest::spawn(async move {
                        let _ = written.await;
                    });
                    Ok(Ok(be_wasm_root_api::KeptThumbnail {
                        width,
                        height,
                        current: true,
                        app: keep.app,
                        source: keep.source,
                    }))
                })
            }
        }
    }

    /// The names of `blocks`, in their order, as the stack's graph holds them.
    pub fn block_names(
        &self,
        blocks: Vec<be_wasm_ops::ids::BlockId>,
    ) -> Answer<Vec<Option<String>>> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => hosted(host::block_names(blocks)),
            Self::Instance(stack) => stack.ask(|connection| stack::block_names(connection, blocks)),
        }
    }

    /// Does what the person asked.
    pub fn ask_core(&self, command: CoreCommand) -> Answer<()> {
        match self {
            Self::Host => hosted(host::ask_core(command)),
            Self::Instance(stack) => stack.ask(|connection| stack::ask_core(connection, command)),
        }
    }

    /// Makes the secret `command` asks for: dropping the answer before it comes cancels it.
    pub fn make_secret(&self, command: SecretCommand) -> Answer<Option<CoreSecret>> {
        match self {
            Self::Host => hosted(host::make_secret(command)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::make_secret(connection, command))
            }
        }
    }

    /// The editor that shows `shown`, or why none does.
    pub fn editor_of(&self, shown: Shown) -> Answer<Result<EditorApp, String>> {
        match self {
            Self::Host => hosted(host::editor_of(shown)),
            Self::Instance(stack) => stack.ask(|connection| stack::editor_of(connection, shown)),
        }
    }

    /// Opens `shown`'s editor in the app the root spawned as `instance`.
    pub fn open_editor(&self, instance: u64, shown: Shown) -> Answer<Result<OpenedEditor, String>> {
        match self {
            Self::Host => hosted(host::open_editor(instance, shown)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::open_editor(connection, instance, shown))
            }
        }
    }

    pub fn tell_shell(&self, instance: u64, editor: u64, messages: Vec<u8>) -> Answer<()> {
        match self {
            Self::Host => hosted(host::tell_shell(instance, editor, messages)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::tell_shell(connection, instance, editor, messages))
            }
        }
    }

    /// What the editors the stack serves asked to close (`EditorAsks`), once it differs from the
    /// generation `seen`.
    pub fn editor_asks(&self, seen: u64) -> Answer<EditorAsks> {
        match self {
            Self::Host => hosted(host::editor_asks(seen)),
            Self::Instance(stack) => stack.ask(|connection| stack::editor_asks(connection, seen)),
        }
    }

    pub fn close_editor(&self, instance: u64, editor: u64) -> Answer<()> {
        match self {
            Self::Host => hosted(host::close_editor(instance, editor)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::close_editor(connection, instance, editor))
            }
        }
    }

    /// The app the root spawned as `instance` stopped: the stack lets go of every editor it
    /// opened there, its answer not waited for, so it may be told outside an executor's step
    /// (as an app's last `Embedded` is dropped with the executor). The host hears it of the
    /// sandbox itself.
    pub fn let_go(&self, instance: u64) {
        match self {
            Self::Host => {}
            Self::Instance(stack) => stack.tell(|connection| stack::let_go(connection, instance)),
        }
    }

    /// The frames the app the root spawned as `instance` sent for the stack.
    pub fn forward(&self, instance: u64, frames: Vec<Vec<u8>>) -> Answer<()> {
        match self {
            Self::Host => hosted(host::forward(instance, frames)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::forward(connection, instance, frames))
            }
        }
    }

    /// The editors the stack wants run with no view, once they differ from the generation
    /// `seen`: none through the host, which runs its host components itself until the root
    /// always reaches the instance (plans/host_as_platform_adapter.md, step 8).
    pub fn headless(&self, seen: u64) -> Answer<be_wasm_stack_api::HeadlessEditors> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => answered_by_the_host(),
            Self::Instance(stack) => stack.ask(|connection| stack::headless(connection, seen)),
        }
    }

    /// Opens the headless editor `key` in the app the root spawned as `instance`.
    pub fn open_headless(&self, instance: u64, key: u64) -> Answer<Result<OpenedEditor, String>> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => {
                Box::pin(async { Ok(Err("the host runs no headless editors".to_owned())) })
            }
            Self::Instance(stack) => {
                stack.ask(|connection| stack::open_headless(connection, instance, key))
            }
        }
    }

    /// Tells the stack the headless editor `key` failed, for `why`.
    pub fn headless_failed(&self, key: u64, why: String) -> Answer<()> {
        match self {
            // plans/host_as_platform_adapter.md, step 8: remove
            Self::Host => Box::pin(async { Ok(()) }),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::headless_failed(connection, key, why))
            }
        }
    }

    /// What the stack sent the apps the root spawned since the last call, once it sent some.
    pub fn forwarded(&self) -> Answer<Vec<RelayedFrames>> {
        match self {
            Self::Host => hosted(host::forwarded()),
            Self::Instance(stack) => stack.ask(stack::forwarded),
        }
    }

    pub fn show_children(
        &self,
        instance: u64,
        editor: u64,
        view: u64,
        children: Vec<ShownChild>,
    ) -> Answer<()> {
        match self {
            Self::Host => hosted(host::show_children(instance, editor, view, children)),
            Self::Instance(stack) => stack.ask(|connection| {
                stack::show_children(connection, instance, editor, view, children)
            }),
        }
    }

    pub fn tell_editor(&self, instance: u64, editor: u64, event: Vec<u8>) -> Answer<()> {
        match self {
            Self::Host => hosted(host::tell_editor(instance, editor, event)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::tell_editor(connection, instance, editor, event))
            }
        }
    }

    pub fn show_panel(&self, instance: u64, editor: u64, panel: Vec<u8>) -> Answer<()> {
        match self {
            Self::Host => hosted(host::show_panel(instance, editor, panel)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::show_panel(connection, instance, editor, panel))
            }
        }
    }

    pub fn assign_size(&self, instance: u64, editor: u64, size: ViewSize) -> Answer<()> {
        match self {
            Self::Host => hosted(host::assign_size(instance, editor, size)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::assign_size(connection, instance, editor, size))
            }
        }
    }

    pub fn dock(&self, instance: u64, editor: u64, updates: Vec<u8>) -> Answer<()> {
        match self {
            Self::Host => hosted(host::dock(instance, editor, updates)),
            Self::Instance(stack) => {
                stack.ask(|connection| stack::dock(connection, instance, editor, updates))
            }
        }
    }
}

/// Relays the settings the host applies itself from the stack's instance `stack` to the host
/// (guides/blocks/workspaces.md, "Settings the host applies itself"): what it holds of each kind
/// (`held-settings`) the host applies (`host.apply-settings`), each watched from generation 0,
/// as the instance counts its own. Called for each instance the root reaches the stack through,
/// right after `reach_through`; the watches end once it is let go of. The host's writes are
/// relayed apart (`relay_settings_writes`).
pub fn relay_settings(stack: &Stack) {
    for kind in [SettingsKind::Display, SettingsKind::Input] {
        // Its calls of the instance fail once it is let go of, which ends it.
        let instance = Reach::Instance(stack.clone());
        be_wasm_ops::guest::spawn(async move {
            let mut seen = 0;
            while let Ok(held) = instance.held_settings(kind, seen).await {
                seen = held.generation;
                if let Some(read) = held.read
                    && host::apply_settings(kind, read).await.is_err()
                {
                    return;
                }
            }
        });
    }
}

/// Relays the host's writes to the settings it applies itself (`host.settings-writes`) for the
/// root's life, each to the instance the root reaches when it comes (`write-settings`):
/// `refused` says why one was not written, the instance having refused it or being gone. One
/// an instance took before the root let go of it reaches its blocks only if that instance wrote
/// it before it was dropped; it is not sent to the next. Called once, at start.
pub fn relay_settings_writes(refused: impl Fn(String) + 'static) {
    be_wasm_ops::guest::spawn(async move {
        while let Ok(writes) = host::settings_writes().await {
            for kind in writes {
                match reach().write_settings(kind.kind, kind.writes).await {
                    Ok(Ok(())) => {}
                    Ok(Err(why)) | Err(why) => refused(why),
                }
            }
        }
    });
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
                    until_in_step(|_| matches!(reach(), Reach::Instance(_))).await;
                    let answer = push(&reach(), ask.ask).await;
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
    let mut connected = false;
    follow(
        |reach, seen| match reach {
            Reach::Instance(stack) => {
                Some(stack.ask(|connection| stack::in_step(connection, seen)))
            }
            Reach::Host => None,
        },
        |in_step| in_step.generation,
        move |heard| match heard {
            Heard::Reached(_) => connected = false,
            Heard::Said(in_step) => {
                if in_step.connected && !connected {
                    tell(PushSync::Again);
                }
                connected = in_step.connected;
            }
            Heard::Failed(_) => {}
        },
    );
    let mut accounts = None;
    follow(
        |reach, seen| match reach {
            Reach::Instance(_) => Some(reach.core(seen)),
            Reach::Host => None,
        },
        |core| core.generation,
        move |heard| match heard {
            Heard::Reached(_) => accounts = None,
            Heard::Said(core) => {
                let keeps = !core.accounts.is_empty();
                if accounts == Some(true) && !keeps {
                    tell(PushSync::NoAccounts);
                }
                accounts = Some(keeps);
            }
            Heard::Failed(_) => {}
        },
    );
}

/// How the stack `reach` answers a push ask of the host's.
async fn push(reach: &Reach, ask: be_wasm_root_api::PushAskKind) -> be_wasm_root_api::PushAnswer {
    use be_wasm_root_api::{PushAnswer, PushAskKind};
    const NONE: &str = "the root reaches no block stack's instance";
    let Reach::Instance(stack) = reach else {
        return match ask {
            PushAskKind::Key => PushAnswer::Key(Err(NONE.to_owned())),
            PushAskKind::Open(_) => PushAnswer::Shown(None),
            _ => PushAnswer::Done(Err(NONE.to_owned())),
        };
    };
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
        PushAskKind::Pressed {
            organization,
            block,
        } => PushAnswer::Done(flat(
            stack
                .ask(|connection| stack::open_pushed(connection, organization, block))
                .await,
        )),
        PushAskKind::Open(push) => PushAnswer::Shown(
            stack
                .ask(|connection| stack::open_push(connection, push))
                .await
                .ok()
                .flatten(),
        ),
    }
}

/// Relays what happened to the app (`host.lifecycle`: backgrounded, back in the foreground, a
/// hurried frame) for the root's life, each to the stack the root reaches when it comes
/// (`lifecycle`), as the host tells its own. Called once, at start.
pub fn relay_lifecycle() {
    be_wasm_ops::guest::spawn(async move {
        while let Ok(changes) = host::lifecycle().await {
            for change in changes {
                // A stack reached later hears a hurried stretch already under way, and what the host
                // last told of the device.
                use be_wasm_stack_api::Lifecycle;
                match change {
                    Lifecycle::Hurried => HURRIED.set(true),
                    Lifecycle::Unhurried => HURRIED.set(false),
                    Lifecycle::Rest { .. } | Lifecycle::PushDevice(_) | Lifecycle::SavesHeld(_) => {
                        DEVICE.with_borrow_mut(|device| {
                            device.retain(|told| {
                                std::mem::discriminant(told) != std::mem::discriminant(&change)
                            });
                            device.push(change);
                        })
                    }
                    Lifecycle::Background | Lifecycle::Foreground => {}
                }
                // An instance gone hears nothing more; the next one reached hears what comes.
                let _ = reach().lifecycle(change).await;
            }
        }
    });
}

/// Answers `be3:root`'s `stack-state.in-step`, which every root built on be-sdk-root exports:
/// which stack the root reaches and what drive waits on of its instance (`Reach::in_step`), once
/// it differs from the generation `seen`, the root's own counting, as a watch answers. One task
/// relays it for the root's life, starting its watch afresh as the root reaches another stack; an
/// instance that cannot say is busy saying why, so drive waits rather than taking it as idle.
pub fn in_step(seen: u64) -> Pin<Box<dyn Future<Output = StackInStep>>> {
    if IN_STEP.with_borrow_mut(|relay| !std::mem::replace(&mut relay.running, true)) {
        relay_in_step();
    }
    Box::pin(async move {
        until_in_step(move |relay| {
            relay
                .value
                .as_ref()
                .is_some_and(|value| value.generation != seen)
        })
        .await;
        IN_STEP.with_borrow(|relay| relay.value.clone().unwrap_or_default())
    })
}

/// What `in_step` relays, for the root's life.
#[derive(Default)]
struct InStepRelay {
    /// What it answers, in the root's own generations.
    value: Option<StackInStep>,
    /// Whether the task relaying it runs.
    running: bool,
    /// Counts each change of the reach, which starts the relay's watch, and `relay_editor_asks`'s,
    /// afresh.
    reach_epoch: u64,
    /// What waits on it to change.
    wakers: Vec<Waker>,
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

/// Takes in what the stack the root reached in `epoch` said, unless it reaches another since,
/// counting a change in the root's generations.
fn publish_in_step(instance: Option<InStep>) {
    change_in_step(|relay| {
        let generation = relay.value.as_ref().map_or(0, |value| value.generation);
        let now = StackInStep {
            generation,
            instance,
        };
        if relay.value.as_ref() != Some(&now) {
            relay.value = Some(StackInStep {
                generation: generation + 1,
                ..now
            });
        }
    });
}

/// Watches what drive waits on of the stack's instance the root reaches, for the root's life,
/// publishing each change (`follow`): none while it reaches its host, which reads its own stack
/// itself.
fn relay_in_step() {
    follow(
        |reach, seen| match reach {
            Reach::Host => None,
            Reach::Instance(stack) => {
                Some(stack.ask(|connection| stack::in_step(connection, seen)))
            }
        },
        |said| said.generation,
        |heard| match heard {
            Heard::Reached(Reach::Host) => publish_in_step(None),
            Heard::Reached(Reach::Instance(_)) => {}
            Heard::Said(said) => publish_in_step(Some(said)),
            Heard::Failed(why) => publish_in_step(Some(InStep {
                generation: 0,
                busy: vec![format!(
                    "the block stack's instance did not say whether it is busy: {why}"
                )],
                unsynced: vec![format!(
                    "the block stack's instance did not say whether it is in step: {why}"
                )],
                on_server: false,
                connected: false,
                // What it cannot say might be lost: a close asks.
                unsaved: true,
                running: Vec::new(),
            })),
        },
    );
}

/// What a watch `follow` follows heard of the stack the root reaches.
pub enum Heard<T> {
    /// The root reaches this stack from now on: what was heard of the last is over.
    Reached(Reach),
    /// The watch's value, once it differs from the last heard.
    Said(T),
    /// The stack did not answer, and is not asked again until the root reaches another.
    Failed(String),
}

/// Follows a watch of the stack the root reaches, for the root's life: `ask` asks it for the
/// value once it differs from the generation `seen` (none where the stack has no such watch),
/// `generation` reads a value's, and `heard` hears each, and each stack reached. It starts
/// afresh, from generation 0, as the root reaches another stack (`InStepRelay::reach_epoch`), so
/// a watch asked of the host before the root reached its instance does not wait on the host
/// for good, and an answer of a stack no longer reached is never heard.
pub fn follow<T: 'static>(
    ask: impl Fn(&Reach, u64) -> Option<Answer<T>> + 'static,
    generation: impl Fn(&T) -> u64 + 'static,
    mut heard: impl FnMut(Heard<T>) + 'static,
) {
    be_wasm_ops::guest::spawn(async move {
        loop {
            let (reach, epoch) = IN_STEP.with_borrow(|relay| (reach(), relay.reach_epoch));
            let changed = move || until_in_step(move |relay| relay.reach_epoch != epoch);
            heard(Heard::Reached(reach.clone()));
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
    });
}

/// Does what the editors of the stack the root reaches asked to close (`Reach::editor_asks`), for
/// the root's life: `session` each time the session's editor closed itself, which closes the
/// host as the root's own Close does, and `let_go` for each editor the shell or a placer closed,
/// whose place the root lets go of. It starts afresh as the root reaches another stack, whose
/// count of the session's closes starts where it is.
pub fn relay_editor_asks(session: impl Fn() + 'static, let_go: impl Fn(u64, u64) + 'static) {
    let mut session_closes = None;
    follow(
        |reach, seen| Some(reach.editor_asks(seen)),
        |closing| closing.generation,
        move |heard| match heard {
            Heard::Reached(_) => {
                session_closes = None;
                // The stack reached afresh has said nothing of its shell's layout yet.
                crate::embedded::set_phone(false);
            }
            Heard::Said(closing) => {
                if session_closes.is_some_and(|before| closing.session_closes > before) {
                    session();
                }
                session_closes = Some(closing.session_closes);
                crate::embedded::set_phone(closing.phone_layout);
                for editor in closing.editors {
                    let_go(editor.instance, editor.editor);
                }
            }
            Heard::Failed(_) => {}
        },
    );
}
