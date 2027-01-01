//! The editors the block stack's instance wants run with no view (`be3:stack`'s `headless`):
//! the host components of the blocks this device hosts (projects/be3/guides/blocks/hosted.md, "Hosting"),
//! the exporters of artifacts, and the commands its host's task runs.
//! The root spawns each one's app (`Embedded::spawn_app`, asked for no screens), has the stack
//! open it there (`Embedded::open_headless`), paces it with its own frames (`frame`), and lets
//! go of it once the stack lists it no more, which stops its app. One whose app failed (its open
//! refused, or it stopped) is let go of and told to the stack (`headless-failed`), which stops
//! wanting it; it is not spawned again while the stack still lists it.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    future::Future,
    pin::Pin,
    rc::Rc,
    time::Duration,
};

use be_sdk_api::{SurfaceFormat, SurfaceSpec};
use be_wasm_stack_api::{HeadlessEditor, HeadlessRole};

use crate::embedded::Embedded;
use crate::stack::Stack;

/// What runs the headless editors' apps (`Headless`): the root's embedded apps, or a test's.
pub(crate) trait Apps {
    type App: Clone;
    /// Spawns the app of `editor` at the frame clock's `now`, having the stack open the editor
    /// in it.
    fn spawn(&mut self, editor: &HeadlessEditor, now: Duration) -> Self::App;
    /// Why `app` failed, once it did: its open refused, or it stopped.
    fn failure(&self, app: &Self::App) -> Option<String>;
    /// Tells the stack the headless editor `editor` failed, for `why`.
    fn failed(&mut self, editor: &HeadlessEditor, why: String);
}

/// The headless editors the stack lists, and the app running each.
pub(crate) struct Headless<A> {
    /// The headless editors the stack lists now, as last heard.
    wanted: Vec<HeadlessEditor>,
    /// The app running each, by its key.
    running: BTreeMap<u64, A>,
    /// The keys whose apps failed, not spawned again while the stack still lists them.
    failed: BTreeSet<u64>,
}

impl<A> Default for Headless<A> {
    fn default() -> Self {
        Self {
            wanted: Vec::new(),
            running: BTreeMap::new(),
            failed: BTreeSet::new(),
        }
    }
}

impl<A: Clone> Headless<A> {
    /// Takes in what the stack lists now.
    pub(crate) fn hear(&mut self, wanted: Vec<HeadlessEditor>) {
        self.wanted = wanted;
    }

    /// Lets go of every app and what was heard: the root reaches the stack another way, whose
    /// list is heard afresh.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Lets go of the apps of the editors the stack lists no more and of those that failed,
    /// telling the stack of each that failed, spawns the app of each listed that runs none and
    /// did not fail, at `now`, and answers the apps running.
    pub(crate) fn reconcile(&mut self, apps: &mut impl Apps<App = A>, now: Duration) -> Vec<A> {
        let wanted = &self.wanted;
        self.failed
            .retain(|key| wanted.iter().any(|editor| editor.key == *key));
        let mut failed = Vec::new();
        self.running.retain(|key, app| {
            if !wanted.iter().any(|editor| editor.key == *key) {
                return false;
            }
            match apps.failure(app) {
                Some(why) => {
                    failed.push((*key, why));
                    false
                }
                None => true,
            }
        });
        for (key, why) in failed {
            self.failed.insert(key);
            let editor = self.wanted.iter().find(|editor| editor.key == key);
            apps.failed(editor.expect("only those listed are kept running"), why);
        }
        for editor in &self.wanted {
            if self.running.contains_key(&editor.key) || self.failed.contains(&editor.key) {
                continue;
            }
            let app = apps.spawn(editor, now);
            self.running.insert(editor.key, app);
        }
        self.running.values().cloned().collect()
    }

    /// Whether `reconcile` has something to do: what the stack lists changed since, or an app
    /// failed.
    pub(crate) fn unsettled(&self, apps: &impl Apps<App = A>) -> bool {
        let listed = |key: &u64| self.wanted.iter().any(|editor| editor.key == *key);
        let runs = |key: &u64| self.running.contains_key(key) || self.failed.contains(key);
        self.running
            .iter()
            .any(|(key, app)| !listed(key) || apps.failure(app).is_some())
            || self.wanted.iter().any(|editor| !runs(&editor.key))
    }

    pub(crate) fn apps(&self) -> Vec<A> {
        self.running.values().cloned().collect()
    }
}

/// The root's embedded apps, as what runs its headless editors.
struct Embedding;

impl Apps for Embedding {
    type App = Embedded;

    fn spawn(&mut self, editor: &HeadlessEditor, now: Duration) -> Embedded {
        let app = Embedded::spawn_app(
            editor.app.clone(),
            editor.module.clone(),
            // A headless editor (a host component, an artifact's exporter, a command) reaches no
            // platform.
            Vec::new(),
            // It draws nothing.
            SurfaceSpec {
                format: SurfaceFormat::Rgba8Unorm,
                render: false,
            },
            Rc::default(),
            now,
            // The commands a task runs are the host's own program.
            matches!(editor.role, HeadlessRole::Command { .. }),
        );
        let opening = app.clone();
        let key = editor.key;
        be_wasm_ops::guest::spawn(async move {
            // Refused, it failed: the next frame lets go of it and tells the stack.
            if let Err(why) = opening.open_headless(key).await {
                opening.stop(why);
                crate::embedded::apps_changed();
            }
        });
        app
    }

    fn failure(&self, app: &Embedded) -> Option<String> {
        app.failure()
    }

    fn failed(&mut self, editor: &HeadlessEditor, why: String) {
        if matches!(editor.role, HeadlessRole::Command { .. })
            && let Some(ended) = COMMAND_ENDED.take()
        {
            ended.send(why.clone());
        }
        let key = editor.key;
        let told = crate::stack::reached(|stack| stack.headless_failed(key, why));
        be_wasm_ops::guest::spawn(async move {
            // A stack that stopped answering is let go of with its list.
            let _ = told.await;
        });
    }
}

/// Answers why the app of the commands the stack has the root run stopped, which it does as they
/// exit, whatever they exit with, or that it could not run them: whoever asked last hears.
pub async fn command_ended() -> String {
    let (ended, hears) = be_wasm_ops::guest::oneshot();
    COMMAND_ENDED.set(Some(ended));
    match hears.await {
        Some(why) => why,
        // Another asks since.
        None => std::future::pending().await,
    }
}

thread_local! {
    /// Who waits for the commands to end (`command_ended`).
    static COMMAND_ENDED: RefCell<Option<be_wasm_ops::guest::Sender<String>>> =
        const { RefCell::new(None) };
    static HEADLESS: RefCell<Headless<Embedded>> = RefCell::new(Headless::default());
    /// Which hearing of the list is the one that counts: each new one ends those before it.
    static EPOCH: Cell<u64> = const { Cell::new(0) };
}

/// Hears the headless editors the stack's instance `stack` wants from now on, ending the hearing
/// before and letting go of its apps: those of the list heard of `stack` are spawned anew.
pub(crate) fn hear_through(stack: Stack) {
    let epoch = EPOCH.get() + 1;
    EPOCH.set(epoch);
    HEADLESS.with_borrow_mut(Headless::reset);
    crate::embedded::apps_changed();
    be_wasm_ops::guest::spawn(async move {
        let mut seen = 0;
        while let Ok(heard) = stack.headless(seen).await {
            if EPOCH.get() != epoch || !crate::stack::reaches(&stack) {
                return;
            }
            seen = heard.generation;
            HEADLESS.with_borrow_mut(|headless| headless.hear(heard.editors));
            // The root frames again, which spawns and lets go of their apps.
            crate::embedded::apps_changed();
        }
    });
}

/// Spawns and lets go of the apps of the headless editors the stack lists, at the frame clock's
/// `now` (`Headless::reconcile`), then asks each app for a frame (`Embedded::frame`), which it
/// needs to run, answering once each answered or the frame's deadline passed, whichever is
/// first, as the root waits for the apps it shows. Each call does both afresh: an app that
/// stalls (one that never says hello) holds up no other, and the next call finds it past its
/// load timeout (`Embedded::frame`), so the one after lets go of it and tells the stack.
pub fn frame(now: Duration) -> impl Future<Output = ()> + use<> {
    let frames: Vec<Pin<Box<dyn Future<Output = ()>>>> = HEADLESS
        .with_borrow_mut(|headless| headless.reconcile(&mut Embedding, now))
        .into_iter()
        .map(|app| -> Pin<Box<dyn Future<Output = ()>>> {
            app.unshown();
            Box::pin(async move { app.frame(now).await })
        })
        .collect();
    // Asked for only with an app to wait for: a call let go of at once steps the root again to hear
    // that it was.
    let deadline = (!frames.is_empty()).then(be_wasm_root_api::host::guest::deadline);
    async move {
        let Some(deadline) = deadline else {
            return;
        };
        let mut frames = std::pin::pin!(crate::children::All(frames));
        let mut deadline = std::pin::pin!(deadline);
        // Dropped once the deadline passes, a frame asked for is still taken in when its app
        // presents it (`Embedded::frame`).
        std::future::poll_fn(|context| {
            match frames.as_mut().poll(context).is_ready()
                || deadline.as_mut().poll(context).is_ready()
            {
                true => std::task::Poll::Ready(()),
                false => std::task::Poll::Pending,
            }
        })
        .await;
    }
}

/// Has the app of every headless editor end and stop (`Embedded::shut_down`), answering once each
/// did: what a root that ends asks before it stops the stack.
pub async fn shut_down() {
    let ended: Vec<Pin<Box<dyn Future<Output = ()>>>> = apps()
        .into_iter()
        .map(|app| -> Pin<Box<dyn Future<Output = ()>>> {
            Box::pin(async move { app.shut_down().await })
        })
        .collect();
    crate::children::All(ended).await;
}

/// When the headless editors next want a frame of the root (`frame`), on the frame clock: at once
/// while one is to be spawned, started or let go of, as only a frame does those, and what the
/// root heard while it drew one came too late for that one.
pub fn next() -> Option<Duration> {
    HEADLESS.with_borrow(|headless| {
        let now = headless.unsettled(&Embedding) || headless.running.values().any(Embedded::starts);
        match now {
            true => Some(Duration::ZERO),
            false => {
                let apps = headless.running.values();
                apps.filter_map(|app| app.wants().next).min()
            }
        }
    })
}

/// The apps running headless editors, which the root's Running Apps panel lists with the rest.
pub fn apps() -> Vec<Embedded> {
    HEADLESS.with_borrow(Headless::apps)
}

#[cfg(test)]
mod tests;
