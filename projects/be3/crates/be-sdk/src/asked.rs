use be_lib_stable_hash::HashMap;
use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll, Waker},
};

use be_sdk_api::{
    EditorInstanceId, Failure, FileSave,
    ops::{
        OpError, OpId,
        guest::{self, Pending, Stream},
    },
    shell::guest as shell,
    shell_types::ShellMessage,
};

/// An editor as its host serves it.
#[derive(Clone, Copy)]
struct Held {
    /// The `editor` its host opened it as, under which it tells the shell around it.
    editor: OpId,
    /// What its calls are made under: the grant it is served by, as held now.
    under: OpId,
    /// The last call made for it that makes a block (`child-placements.after`).
    made: Option<OpId>,
}

thread_local! {
    static EDITORS: RefCell<HashMap<EditorInstanceId, Held>> = RefCell::new(HashMap::default());
}

/// Has the calls of `instance`, open as `editor`, made under `under` from now on.
pub(crate) fn held(instance: EditorInstanceId, editor: OpId, under: OpId) {
    EDITORS.with(|editors| {
        editors
            .borrow_mut()
            .entry(instance)
            .or_insert(Held {
                editor,
                under,
                made: None,
            })
            .under = under;
    });
}

/// Tells the shell around `instance` its `messages`.
pub(crate) fn tell(instance: EditorInstanceId, messages: Vec<ShellMessage>) {
    if let Some(held) = EDITORS.with(|editors| editors.borrow().get(&instance).copied()) {
        guest::with_parent(held.editor, || shell::tell(messages));
    }
}

/// Notes the call `op` of `instance`, which makes a block.
pub(crate) fn made(instance: EditorInstanceId, op: OpId) {
    EDITORS.with(|editors| {
        if let Some(held) = editors.borrow_mut().get_mut(&instance) {
            held.made = Some(op);
        }
    });
}

pub(crate) fn last_made(instance: EditorInstanceId) -> Option<OpId> {
    EDITORS.with(|editors| editors.borrow().get(&instance)?.made)
}

pub(crate) fn closed(instance: EditorInstanceId) {
    EDITORS.with(|editors| editors.borrow_mut().remove(&instance));
}

/// Calls `each` with every item of `stream`, until the task is canceled, which closes it.
pub(crate) fn follow<T: for<'any> be_wasm_schema::Decode<'any> + 'static>(
    mut stream: Stream<T>,
    mut each: impl FnMut(T) + 'static,
) -> Task {
    spawn(async move {
        while let Some(item) = stream.recv().await {
            each(item);
        }
    })
}

pub(crate) fn asking<R>(instance: Option<EditorInstanceId>, ask: impl FnOnce() -> R) -> R {
    let editor = instance
        .and_then(|instance| EDITORS.with(|editors| editors.borrow().get(&instance).copied()));
    match editor {
        Some(held) => guest::with_parent(held.under, ask),
        None => ask(),
    }
}

pub(crate) trait Refused {
    fn refused(error: OpError) -> Self;
}

impl<T> Refused for Result<T, Failure> {
    fn refused(error: OpError) -> Self {
        Err(Failure::from(error))
    }
}

impl Refused for be_sdk_api::StoredPick {
    fn refused(error: OpError) -> Self {
        Err(Failure::from(error).to_string())
    }
}

impl Refused for be_sdk_api::Stepped {
    fn refused(_: OpError) -> Self {
        Self::Never
    }
}

/// Whether something was done (`Editor::changes_made`).
impl Refused for bool {
    fn refused(_: OpError) -> Self {
        false
    }
}

impl Refused for FileSave {
    fn refused(error: OpError) -> Self {
        FileSave::Failed(Failure::from(error).to_string())
    }
}

pub struct Asked<T>(Pin<Box<dyn Future<Output = Option<T>>>>);

impl<T: 'static> Asked<T> {
    pub(crate) fn of(pending: Pending<T>) -> Self
    where
        T: Refused + for<'any> be_wasm_schema::Decode<'any>,
    {
        Self(Box::pin(async move {
            match pending.await {
                Ok(answer) => Some(answer),
                Err(OpError::Canceled) => None,
                Err(error) => Some(T::refused(error)),
            }
        }))
    }

    /// What `future` answers, `None` when what it waited on was canceled.
    pub(crate) fn from_future(future: impl Future<Output = Option<T>> + 'static) -> Self {
        Self(Box::pin(future))
    }

    pub fn map<U>(self, map: impl FnOnce(T) -> U + 'static) -> Asked<U> {
        Asked(Box::pin(async move { self.await.map(map) }))
    }
}

impl<T: 'static> Asked<Result<T, Failure>> {
    /// Asks `next` with what this answered, unless it failed: `host.fetch(request)
    /// .and_then(Response::json::<Reply>)` reads a whole JSON answer.
    pub fn and_then<U: 'static>(
        self,
        next: impl FnOnce(T) -> Asked<Result<U, Failure>> + 'static,
    ) -> Asked<Result<U, Failure>> {
        Asked(Box::pin(async move {
            match self.await? {
                Ok(value) => next(value).await,
                Err(failure) => Some(Err(failure)),
            }
        }))
    }
}

impl<T> Future for Asked<T> {
    type Output = Option<T>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<T>> {
        self.0.as_mut().poll(context)
    }
}

#[derive(Default)]
struct TaskState {
    canceled: Cell<bool>,
    finished: Cell<bool>,
    waker: RefCell<Option<Waker>>,
    /// What it runs, but while that is polled.
    future: RefCell<Option<Pin<Box<dyn Future<Output = ()>>>>>,
}

#[derive(Clone, Default)]
pub struct Task(Rc<TaskState>);

impl Task {
    /// Drops what it runs at once, so the host hears that a call it waits on is withdrawn before
    /// any call made after.
    pub fn cancel(&self) {
        self.0.canceled.set(true);
        let future = self.0.future.take();
        drop(future);
        if let Some(waker) = self.0.waker.borrow_mut().take() {
            waker.wake();
        }
    }

    pub fn is_finished(&self) -> bool {
        self.0.finished.get() || self.0.canceled.get()
    }
}

pub(crate) fn spawn(future: impl Future<Output = ()> + 'static) -> Task {
    let task = Task(Rc::default());
    run(&task, future);
    task
}

/// Runs `future` as `task`, which may have been handed out before it could start.
pub(crate) fn run(task: &Task, future: impl Future<Output = ()> + 'static) {
    let state = Rc::clone(&task.0);
    if state.canceled.get() {
        return;
    }
    *state.future.borrow_mut() = Some(Box::pin(future));
    guest::spawn(std::future::poll_fn(move |context| {
        let future = state.future.take();
        let Some(mut future) = future.filter(|_| !state.canceled.get()) else {
            return Poll::Ready(());
        };
        match future.as_mut().poll(context) {
            Poll::Ready(()) => {
                state.finished.set(true);
                Poll::Ready(())
            }
            // Canceled as it ran.
            Poll::Pending if state.canceled.get() => Poll::Ready(()),
            Poll::Pending => {
                *state.future.borrow_mut() = Some(future);
                *state.waker.borrow_mut() = Some(context.waker().clone());
                Poll::Pending
            }
        }
    }));
}
