use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, VecDeque},
    future::Future,
    marker::PhantomData,
    pin::Pin,
    rc::Rc,
    sync::{Arc, Mutex},
    task::{Context, Poll, Wake, Waker},
};

use be_wasm_schema::{Decode, Encode};

use crate::{
    Carried, Connection, Incoming, Method, OpError, OpId, Outcome, Side, Started, decode, scrub,
};

pub type LocalFuture<T> = Pin<Box<dyn Future<Output = T>>>;

pub enum Serve {
    Done(Outcome),
    Later(LocalFuture<Outcome>),
    Resource {
        instance: Rc<dyn Any>,
        on_drop: Box<dyn FnOnce() -> LocalFuture<()>>,
    },
}

pub type Dispatch = Box<dyn Fn(&Resources, Started) -> Serve>;

pub struct Resources<'a>(&'a RefCell<BTreeMap<OpId, Rc<dyn Any>>>);

impl Resources<'_> {
    pub fn get<T: 'static>(&self, op: Option<OpId>) -> Option<Rc<T>> {
        let instance = Rc::clone(self.0.borrow().get(&op?)?);
        instance.downcast().ok()
    }
}

#[derive(Default)]
struct Call {
    outcome: Option<Outcome>,
    items: VecDeque<Vec<u8>>,
    taken: u32,
    taken_bytes: u64,
    waker: Option<Waker>,
}

/// The items a stream was sent and never took, as it was dropped, are zeroed (its answer is,
/// as `ZeroedBytes`), as those it takes are once decoded: they may hold a secret. This covers
/// the side that takes a stream; projects/be3/plans/unified_serialization.md lists what the side that
/// yields one leaves.
impl Drop for Call {
    fn drop(&mut self) {
        for item in &mut self.items {
            scrub(item);
        }
    }
}

enum Serving {
    Task(u64),
    Resource {
        on_drop: Option<Box<dyn FnOnce() -> LocalFuture<()>>>,
    },
}

/// The tasks woken and not yet polled, in the order they were woken, each once: a task woken
/// again before it is polled is polled once for both, as a future polled once sees all that
/// readied it. Queued again for every wake, a task that leaves its waker with several things
/// it waits on (`Embedded::frame`'s apps each keep it) would be polled once per waker, and each
/// poll could leave it with more of them, so the polls a step makes would multiply.
#[derive(Default)]
struct ReadyQueue(Mutex<Ready>);

#[derive(Default)]
struct Ready {
    order: VecDeque<u64>,
    queued: BTreeSet<u64>,
}

impl ReadyQueue {
    fn push(&self, task: u64) {
        let mut ready = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if ready.queued.insert(task) {
            ready.order.push_back(task);
        }
    }

    fn is_empty(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .order
            .is_empty()
    }

    fn pop(&self) -> Option<u64> {
        let mut ready = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let task = ready.order.pop_front()?;
        ready.queued.remove(&task);
        Some(task)
    }
}

struct TaskWaker {
    task: u64,
    ready: Arc<ReadyQueue>,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.ready.push(self.task);
    }
}

struct Inner {
    connection: RefCell<Connection>,
    calls: RefCell<BTreeMap<OpId, Call>>,
    serving: RefCell<BTreeMap<OpId, Serving>>,
    resources: RefCell<BTreeMap<OpId, Rc<dyn Any>>>,
    tasks: RefCell<BTreeMap<u64, Option<LocalFuture<()>>>>,
    /// Each task's one waker, so a future can tell it is the waker it already keeps
    /// (`Waker::will_wake`) and keeps one per task rather than one per poll.
    wakers: RefCell<BTreeMap<u64, Waker>>,
    next_task: Cell<u64>,
    ready: Arc<ReadyQueue>,
    parent: Cell<Option<OpId>>,
    request: Cell<Option<OpId>>,
    dispatch: RefCell<Option<Dispatch>>,
    /// Asks the guest's host for a step (`set_waker`).
    wake: RefCell<Option<Box<dyn Fn()>>>,
    /// The tasks waiting for the next step (`next_step`), woken as it begins.
    later: RefCell<Vec<Waker>>,
    /// The tasks running beside what it serves (`spawn_beside`).
    beside: RefCell<BTreeSet<u64>>,
    /// Whether the task polled now is one of them.
    polls_beside: Cell<bool>,
    /// Whether the call taken in or the task polled now only waits and answers (`waiting`).
    waits: Cell<bool>,
    /// Whether it was called or polled a task not beside since `take_called`, but one that only
    /// waits.
    called: Cell<bool>,
    /// How many steps it began, by which `next_step` knows one began since it waited.
    steps: Cell<u64>,
    /// Which executor this is, unique in the process (`executor`).
    id: u64,
}

thread_local! {
    static CURRENT: RefCell<Vec<Rc<Inner>>> = const { RefCell::new(Vec::new()) };
}

/// Whether this thread is inside an executor's step, where imports may be called and tasks
/// spawned: not while an executor is dropped, say, which drops what its tasks held.
pub fn stepping() -> bool {
    CURRENT.with(|current| !current.borrow().is_empty())
}

fn current() -> Rc<Inner> {
    CURRENT.with(|current| {
        current
            .borrow()
            .last()
            .cloned()
            .expect("an import is called from inside an executor's step")
    })
}

struct Entered;

impl Entered {
    fn enter(inner: &Rc<Inner>) -> Self {
        CURRENT.with(|current| current.borrow_mut().push(Rc::clone(inner)));
        Entered
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        CURRENT.with(|current| current.borrow_mut().pop());
    }
}

pub struct Executor {
    inner: Rc<Inner>,
}

impl Executor {
    pub fn new(dispatch: Dispatch) -> Self {
        Self {
            inner: Rc::new(Inner {
                connection: RefCell::new(Connection::new(Side::Guest)),
                calls: RefCell::new(BTreeMap::new()),
                serving: RefCell::new(BTreeMap::new()),
                resources: RefCell::new(BTreeMap::new()),
                tasks: RefCell::new(BTreeMap::new()),
                next_task: Cell::new(0),
                wakers: RefCell::new(BTreeMap::new()),
                ready: Arc::new(ReadyQueue::default()),
                parent: Cell::new(None),
                request: Cell::new(None),
                dispatch: RefCell::new(Some(dispatch)),
                wake: RefCell::new(None),
                later: RefCell::new(Vec::new()),
                beside: RefCell::new(BTreeSet::new()),
                polls_beside: Cell::new(false),
                waits: Cell::new(false),
                called: Cell::new(false),
                steps: Cell::new(0),
                id: {
                    static NEXT: std::sync::atomic::AtomicU64 =
                        std::sync::atomic::AtomicU64::new(1);
                    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                },
            }),
        }
    }

    pub fn step(&self, frames: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<(), String> {
        self.inner.steps.set(self.inner.steps.get() + 1);
        for later in std::mem::take(&mut *self.inner.later.borrow_mut()) {
            later.wake();
        }
        self.step_again(frames, outbound)
    }

    /// `step` again within the step its host began (a guest that steps until nothing changes):
    /// what waits for the next step (`next_step`) waits on.
    pub fn step_again(
        &self,
        frames: Vec<Vec<u8>>,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<(), String> {
        let _entered = Entered::enter(&self.inner);
        let mut failure = None;
        // Each frame is zeroed once taken in, and any left if a native guest panics.
        let mut frames = crate::ZeroedFrames(frames);
        for frame in &mut frames.0 {
            let received = self.inner.connection.borrow_mut().receive(frame);
            // What it carried (a password) lives on only in what it was decoded into, whether
            // it decoded or not.
            scrub(frame);
            if let Err(error) = received {
                failure.get_or_insert(error.to_string());
                continue;
            }
            self.inner.settle();
        }
        self.inner.settle();
        outbound.extend(self.inner.connection.borrow_mut().take_outbound());
        // What waits for the next step asks for it, once this one ends.
        if !self.inner.later.borrow().is_empty()
            && let Some(wake) = &*self.inner.wake.borrow()
        {
            wake();
        }
        match failure {
            Some(failure) => Err(failure),
            None => Ok(()),
        }
    }

    /// What asks the guest's host for a step: the guest's waker. Work done outside a step
    /// (`enter`) that sends frames calls it, so a step takes them.
    pub fn set_waker(&self, wake: impl Fn() + 'static) {
        *self.inner.wake.borrow_mut() = Some(Box::new(wake));
    }

    /// Asks the guest's host for a step (`set_waker`) if one has anything to do: a task was woken
    /// since the last `step` or `enter` settled, by work done outside both (a channel sent on
    /// between steps), one waits for the next (`next_step`), or frames wait to be sent.
    pub fn ask_if_owed(&self) {
        let owed = !self.inner.ready.is_empty()
            || !self.inner.later.borrow().is_empty()
            || self.inner.connection.borrow().has_outbound();
        if owed && let Some(wake) = &*self.inner.wake.borrow() {
            wake();
        }
    }

    /// Whether anything but what runs beside it (`spawn_beside`) or only waits (`waiting`) ran
    /// since this was last asked: a call made to it, or a task of its own.
    pub fn take_called(&self) -> bool {
        self.inner.called.replace(false)
    }

    /// Runs `run` with this executor current, then polls every task that is ready, whoever woke
    /// it: a caller holds no borrow over this that a task may take, only one within `run`. Frames
    /// the work sent go out with the next `step`, which the waker (`set_waker`) asks for.
    pub fn enter<R>(&self, run: impl FnOnce() -> R) -> R {
        let _entered = Entered::enter(&self.inner);
        let result = run();
        self.inner.settle();
        if self.inner.connection.borrow().has_outbound()
            && let Some(wake) = &*self.inner.wake.borrow()
        {
            wake();
        }
        result
    }
}

impl Drop for Executor {
    fn drop(&mut self) {
        let dispatch = self.inner.dispatch.borrow_mut().take();
        let tasks = std::mem::take(&mut *self.inner.tasks.borrow_mut());
        let resources = std::mem::take(&mut *self.inner.resources.borrow_mut());
        let serving = std::mem::take(&mut *self.inner.serving.borrow_mut());
        drop((dispatch, tasks, resources, serving));
    }
}

impl Inner {
    fn settle(self: &Rc<Self>) {
        loop {
            let event = self.connection.borrow_mut().next_event();
            if let Some(event) = event {
                self.handle(event);
                continue;
            }
            let task = self.ready.pop();
            match task {
                Some(task) => self.poll(task),
                None => return,
            }
        }
    }

    fn handle(self: &Rc<Self>, event: Incoming) {
        match event {
            Incoming::Started(started) => {
                self.waits.set(false);
                let op = started.op;
                let before = self.request.replace(Some(op));
                let served = match self.dispatch.borrow().as_ref() {
                    Some(dispatch) => dispatch(&Resources(&self.resources), started),
                    None => Serve::Done(Outcome::Err(OpError::Canceled)),
                };
                self.request.set(before);
                self.called.set(self.called.get() || !self.waits.get());
                match served {
                    Serve::Done(outcome) => self.connection.borrow_mut().complete(op, outcome),
                    Serve::Later(future) => {
                        let mut future: LocalFuture<Outcome> =
                            Box::pin(UnderRequest { op, future });
                        // Its number is taken before it is first polled, so a task it spawns
                        // then gets another, and what keeps its waker wakes it.
                        let task = self.next_task();
                        if let Poll::Ready(outcome) = self.poll_now(task, &mut future) {
                            self.connection.borrow_mut().complete(op, outcome);
                            return;
                        }
                        let inner = Rc::downgrade(self);
                        self.spawn_as(
                            task,
                            Box::pin(async move {
                                let outcome = future.await;
                                if let Some(inner) = inner.upgrade() {
                                    inner.serving.borrow_mut().remove(&op);
                                    inner.connection.borrow_mut().complete(op, outcome);
                                }
                            }),
                        );
                        self.serving.borrow_mut().insert(op, Serving::Task(task));
                    }
                    Serve::Resource { instance, on_drop } => {
                        self.resources.borrow_mut().insert(op, instance);
                        self.serving.borrow_mut().insert(
                            op,
                            Serving::Resource {
                                on_drop: Some(on_drop),
                            },
                        );
                    }
                }
            }
            Incoming::Yielded { op, mut item } => {
                let mut calls = self.calls.borrow_mut();
                let Some(call) = calls.get_mut(&op) else {
                    // The stream was dropped: nobody takes the item, which may hold a secret.
                    scrub(&mut item);
                    return;
                };
                call.items.push_back(item);
                let waker = call.waker.take();
                drop(calls);
                if let Some(waker) = waker {
                    waker.wake();
                }
            }
            // An answer to a call already dropped (`make-secret` with its dialog closed) is
            // zeroed as it drops here (`ZeroedBytes`).
            Incoming::Completed { op, outcome } => {
                let waker = self.calls.borrow_mut().get_mut(&op).and_then(|call| {
                    call.outcome = Some(outcome);
                    call.waker.take()
                });
                if let Some(waker) = waker {
                    waker.wake();
                }
            }
            Incoming::Credited { .. } => {}
            Incoming::Canceled { op } => {
                self.called.set(true);
                let serving = self.serving.borrow_mut().remove(&op);
                match serving {
                    Some(Serving::Task(task)) => {
                        let future = self.tasks.borrow_mut().remove(&task);
                        self.wakers.borrow_mut().remove(&task);
                        self.beside.borrow_mut().remove(&task);
                        drop(future);
                        self.connection
                            .borrow_mut()
                            .complete(op, Outcome::Err(OpError::Canceled));
                    }
                    Some(Serving::Resource { mut on_drop }) => {
                        let closing = on_drop.take();
                        self.serving
                            .borrow_mut()
                            .insert(op, Serving::Resource { on_drop: None });
                        if let Some(closing) = closing {
                            let inner = Rc::downgrade(self);
                            let closed = closing();
                            self.spawn(Box::pin(async move {
                                closed.await;
                                if let Some(inner) = inner.upgrade() {
                                    inner.end(op);
                                }
                            }));
                        }
                    }
                    None => {}
                }
            }
        }
    }

    fn end(&self, op: OpId) {
        let resource = self.resources.borrow_mut().remove(&op);
        self.serving.borrow_mut().remove(&op);
        self.connection.borrow_mut().complete(op, Outcome::ended());
        drop(resource);
    }

    fn spawn(&self, future: LocalFuture<()>) -> u64 {
        let task = self.next_task();
        self.spawn_as(task, future);
        task
    }

    /// A task's number, never given again.
    fn next_task(&self) -> u64 {
        let task = self.next_task.get() + 1;
        self.next_task.set(task);
        task
    }

    /// Runs `future` as the task `task` (from `next_task`), polled first in this settle.
    fn spawn_as(&self, task: u64, future: LocalFuture<()>) {
        if self.polls_beside.get() {
            self.beside.borrow_mut().insert(task);
        }
        self.tasks.borrow_mut().insert(task, Some(future));
        self.ready.push(task);
    }

    /// The one waker of `task`, made the first time it is asked for.
    fn waker(&self, task: u64) -> Waker {
        self.wakers
            .borrow_mut()
            .entry(task)
            .or_insert_with(|| {
                Waker::from(Arc::new(TaskWaker {
                    task,
                    ready: Arc::clone(&self.ready),
                }))
            })
            .clone()
    }

    /// Polls `future` as the task `task` (taken from `next_task`), which it becomes if it is
    /// still pending (`spawn_as`), so what it keeps of its waker wakes that task.
    fn poll_now<T>(&self, task: u64, future: &mut LocalFuture<T>) -> Poll<T> {
        let waker = self.waker(task);
        let parent = self.parent.replace(None);
        let polled = future.as_mut().poll(&mut Context::from_waker(&waker));
        self.parent.set(parent);
        if polled.is_ready() {
            self.wakers.borrow_mut().remove(&task);
        }
        polled
    }

    fn poll(&self, task: u64) {
        let Some(mut future) = self
            .tasks
            .borrow_mut()
            .get_mut(&task)
            .and_then(Option::take)
        else {
            return;
        };
        let waker = self.waker(task);
        let mut context = Context::from_waker(&waker);
        let parent = self.parent.replace(None);
        let beside = self.beside.borrow().contains(&task);
        self.polls_beside.set(beside);
        self.waits.set(false);
        let polled = future.as_mut().poll(&mut context);
        self.called
            .set(self.called.get() || !(beside || self.waits.get()));
        self.polls_beside.set(false);
        self.parent.set(parent);
        match polled {
            Poll::Ready(()) => {
                self.beside.borrow_mut().remove(&task);
                self.tasks.borrow_mut().remove(&task);
                self.wakers.borrow_mut().remove(&task);
            }
            Poll::Pending => {
                let mut tasks = self.tasks.borrow_mut();
                if let Some(slot) = tasks.get_mut(&task) {
                    *slot = Some(future);
                }
            }
        }
    }

    /// Starts a call under the parent `with_parent` set. One under an op that ended is not sent:
    /// it fails at once as that op did, or canceled if it did not fail.
    fn start(&self, method: Method, args: Carried) -> OpId {
        let mut connection = self.connection.borrow_mut();
        let mut calls = self.calls.borrow_mut();
        let ended = self.parent.get().filter(|parent| !connection.live(*parent));
        let (op, outcome) = match ended {
            None => (connection.start(self.parent.get(), method, args), None),
            Some(parent) => {
                let error = match calls.get(&parent).and_then(|call| call.outcome.as_ref()) {
                    Some(Outcome::Err(error)) => *error,
                    _ => OpError::Canceled,
                };
                (connection.next_op(), Some(Outcome::Err(error)))
            }
        };
        calls.entry(op).or_default().outcome = outcome;
        op
    }

    fn forget(&self, op: OpId) {
        if self.calls.borrow_mut().remove(&op).is_some() {
            self.connection.borrow_mut().cancel(op);
        }
    }
}

/// Polls a request's future with the request as `request()`.
struct UnderRequest {
    op: OpId,
    future: LocalFuture<Outcome>,
}

impl Future for UnderRequest {
    type Output = Outcome;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Outcome> {
        let inner = current();
        let before = inner.request.replace(Some(self.op));
        let polled = self.future.as_mut().poll(context);
        inner.request.set(before);
        polled
    }
}

/// The request being served while its handler or its future runs, so a call can be made under
/// it with `with_parent`: the host then knows which request asks, and the call is canceled
/// when the request ends. None outside a request, including in tasks it spawns.
pub fn request() -> Option<OpId> {
    current().request.get()
}

/// The executor whose step is running, by an id no other executor in the process has, so state
/// kept for one (such as the worker an app's editors share) is never found by the next, as when
/// one test's app ends and another's starts on the same thread.
pub fn executor() -> u64 {
    current().id
}

/// Answers in the executor's next step, which it asks its host for: what would hold one step
/// for as long as its work takes (resealing a large part, say) does it a piece a step, so the
/// guest's steps stay short and what else it serves goes on between them.
pub async fn next_step() {
    let inner = current();
    let began = inner.steps.get();
    std::future::poll_fn(|context| {
        if inner.steps.get() != began {
            return Poll::Ready(());
        }
        inner.later.borrow_mut().push(context.waker().clone());
        Poll::Pending
    })
    .await;
}

pub fn spawn(future: impl Future<Output = ()> + 'static) {
    current().spawn(Box::pin(future));
}

/// `spawn`, for a task that goes on beside what this guest serves (the block stack's worker), with
/// every task it spawns: what they did, they tell the rest of the guest themselves, so it has
/// nothing to look at after a step only they ran in (`Executor::take_called`).
pub fn spawn_beside(future: impl Future<Output = ()> + 'static) {
    let inner = current();
    let task = inner.spawn(Box::pin(future));
    inner.beside.borrow_mut().insert(task);
}

/// The answer to a call that waits for what the guest is to say next and answers it, changing
/// nothing the guest looks at after a step (`Executor::take_called`).
pub fn waiting<T: 'static>(answer: impl Future<Output = T> + 'static) -> LocalFuture<T> {
    current().waits.set(true);
    let mut answer = Box::pin(answer);
    Box::pin(std::future::poll_fn(move |context| {
        let polled = answer.as_mut().poll(context);
        current().waits.set(true);
        polled
    }))
}

pub fn with_parent<R>(parent: OpId, run: impl FnOnce() -> R) -> R {
    let inner = current();
    let before = inner.parent.replace(Some(parent));
    let result = run();
    inner.parent.set(before);
    result
}

pub fn end(resource: OpId) {
    let inner = current();
    let open = matches!(
        inner.serving.borrow().get(&resource),
        Some(Serving::Resource { .. })
    );
    if open {
        inner.end(resource);
    }
}

/// Starts a call of `method` with `args` at once: its `Start` frame is queued as this is called,
/// before the answer is first awaited, so calls go out in the order they were made, whenever
/// each is awaited or spawned.
pub fn call<T, A: Encode>(method: Method, args: &A) -> Pending<T> {
    let inner = current();
    let op = inner.start(method, Carried::of(args));
    Pending {
        op,
        inner,
        finished: false,
        value: PhantomData,
    }
}

/// Tells the host `method` with `args`, which is never answered. Under a parent that ended it goes
/// nowhere, as nobody is left to hear it.
pub fn tell<A: Encode>(method: Method, args: &A) {
    let inner = current();
    let parent = inner.parent.get();
    let mut connection = inner.connection.borrow_mut();
    if parent.is_none_or(|parent| connection.live(parent)) {
        connection.start(parent, method, Carried::of(args));
    }
}

/// Starts a stream of `method` with `args` at once: its `Start` frame is queued as this is
/// called, before its first item is awaited, so it goes out in order with the calls made around
/// it.
pub fn stream<T, A: Encode>(method: Method, args: &A) -> Stream<T> {
    let inner = current();
    let op = inner.start(method, Carried::of(args));
    Stream {
        op,
        inner,
        room: crate::room(method.op),
        finished: false,
        failed: None,
        item: PhantomData,
    }
}

/// Opens a resource with `method` and `args` at once: its `Start` frame is queued as this is
/// called, so it goes out in order with the calls made around it.
pub fn open<A: Encode>(method: Method, args: &A) -> Resource {
    let inner = current();
    let op = inner.start(method, Carried::of(args));
    Resource { op, inner }
}

pub struct Resource {
    op: OpId,
    inner: Rc<Inner>,
}

impl Resource {
    pub fn op(&self) -> OpId {
        self.op
    }

    pub fn ended(&self) -> bool {
        self.inner
            .calls
            .borrow()
            .get(&self.op)
            .is_none_or(|call| call.outcome.is_some())
    }
}

impl Drop for Resource {
    fn drop(&mut self) {
        self.inner.forget(self.op);
    }
}

#[must_use = "dropping a call asks the other side to cancel it; `.detach()` says nobody waits for its answer"]
pub struct Pending<T> {
    op: OpId,
    inner: Rc<Inner>,
    finished: bool,
    value: PhantomData<fn() -> T>,
}

impl<T> Pending<T> {
    pub fn op(&self) -> OpId {
        self.op
    }

    pub fn detach(mut self) {
        self.finished = true;
        self.inner.calls.borrow_mut().remove(&self.op);
    }
}

impl<T> Unpin for Pending<T> {}

impl<T: for<'any> Decode<'any>> Future for Pending<T> {
    type Output = Result<T, OpError>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        if self.finished {
            return Poll::Ready(Err(OpError::Canceled));
        }
        let mut calls = self.inner.calls.borrow_mut();
        let Some(call) = calls.get_mut(&self.op) else {
            drop(calls);
            self.finished = true;
            return Poll::Ready(Err(OpError::Canceled));
        };
        match call.outcome.take() {
            Some(outcome) => {
                calls.remove(&self.op);
                drop(calls);
                self.finished = true;
                Poll::Ready(outcome.decode())
            }
            None => {
                call.waker = Some(context.waker().clone());
                Poll::Pending
            }
        }
    }
}

impl<T> Drop for Pending<T> {
    fn drop(&mut self) {
        if !self.finished {
            self.inner.forget(self.op);
        }
    }
}

pub struct Stream<T> {
    op: OpId,
    inner: Rc<Inner>,
    room: u32,
    finished: bool,
    failed: Option<OpError>,
    item: PhantomData<fn() -> T>,
}

impl<T: for<'any> Decode<'any>> Stream<T> {
    pub fn op(&self) -> OpId {
        self.op
    }

    pub fn recv(&mut self) -> Next<'_, T> {
        Next { stream: self }
    }

    /// Why the stream ended without finishing (canceled, refused), once `recv` answered
    /// `None`; `None` for a stream the other side finished, or one still open.
    pub fn failed(&self) -> Option<OpError> {
        self.failed
    }

    fn poll_next(&mut self, context: &mut Context<'_>) -> Poll<Option<T>> {
        if self.finished {
            return Poll::Ready(None);
        }
        let mut calls = self.inner.calls.borrow_mut();
        let Some(call) = calls.get_mut(&self.op) else {
            drop(calls);
            self.finished = true;
            self.failed = Some(OpError::Canceled);
            return Poll::Ready(None);
        };
        // Room is given back as the next is asked for, so what it did with the last is done: a watch
        // is told what came meanwhile as one.
        if call.taken * 2 >= self.room || call.taken_bytes >= crate::STREAM_WINDOW_BYTES / 2 {
            let items = std::mem::take(&mut call.taken);
            let bytes = std::mem::take(&mut call.taken_bytes);
            self.inner
                .connection
                .borrow_mut()
                .credit(self.op, items, bytes);
        }
        if let Some(mut item) = call.items.pop_front() {
            call.taken += 1;
            call.taken_bytes += item.len() as u64;
            drop(calls);
            let decoded = decode(&item);
            // The item lives on only in what it was decoded into: it may hold a secret.
            scrub(&mut item);
            return Poll::Ready(decoded);
        }
        if let Some(outcome) = call.outcome.take() {
            calls.remove(&self.op);
            drop(calls);
            self.finished = true;
            if let Outcome::Err(error) = outcome {
                self.failed = Some(error);
            }
            return Poll::Ready(None);
        }
        call.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

impl<T> Drop for Stream<T> {
    fn drop(&mut self) {
        if !self.finished {
            self.inner.forget(self.op);
        }
    }
}

pub struct Next<'a, T> {
    stream: &'a mut Stream<T>,
}

impl<T: for<'any> Decode<'any>> Future for Next<'_, T> {
    type Output = Option<T>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        self.stream.poll_next(context)
    }
}

pub struct Oneshot<T> {
    slot: Rc<RefCell<(Option<T>, Option<Waker>)>>,
}

pub struct Sender<T> {
    slot: Rc<RefCell<(Option<T>, Option<Waker>)>>,
}

pub fn oneshot<T>() -> (Sender<T>, Oneshot<T>) {
    let slot = Rc::new(RefCell::new((None, None)));
    (
        Sender {
            slot: Rc::clone(&slot),
        },
        Oneshot { slot },
    )
}

impl<T> Sender<T> {
    pub fn send(self, value: T) {
        let waker = {
            let mut slot = self.slot.borrow_mut();
            slot.0 = Some(value);
            slot.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let waker = self.slot.borrow_mut().1.take();
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> Future for Oneshot<T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let mut slot = self.slot.borrow_mut();
        if let Some(value) = slot.0.take() {
            return Poll::Ready(Some(value));
        }
        if Rc::strong_count(&self.slot) == 1 {
            return Poll::Ready(None);
        }
        slot.1 = Some(context.waker().clone());
        Poll::Pending
    }
}
