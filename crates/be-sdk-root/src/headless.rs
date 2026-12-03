//! The editors the block stack's instance wants run with no view (`be3:stack`'s `headless`):
//! the host components of the blocks this device hosts (guides/blocks/hosted.md, "Hosting").
//! The root spawns each one's app (`Embedded::spawn_app`, asked for no screens), has the stack
//! open it there (`Embedded::open_headless`), paces it with its own frames (`frame`), and lets
//! go of it once the stack lists it no more, which stops its app. One whose app failed (its open
//! refused, or it stopped) is let go of and told to the stack (`headless-failed`), which stops
//! wanting it; it is not spawned again while the stack still lists it. A root that reaches the
//! stack through its host runs none: the host runs its own until the root always reaches the
//! instance (plans/host_as_platform_adapter.md, 5g6).

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    future::Future,
    pin::Pin,
    rc::Rc,
    time::Duration,
};

use be_sdk_api::{SurfaceFormat, SurfaceSpec};
use be_wasm_stack_api::HeadlessEditor;

use crate::embedded::Embedded;
use crate::stack::Reach;

/// What runs the headless editors' apps (`Headless`): the root's embedded apps, or a test's.
pub(crate) trait Apps {
    type App: Clone;
    /// Spawns the app of `editor` at the frame clock's `now`, having the stack open the editor
    /// in it.
    fn spawn(&mut self, editor: &HeadlessEditor, now: Duration) -> Self::App;
    /// Why `app` failed, once it did: its open refused, or it stopped.
    fn failure(&self, app: &Self::App) -> Option<String>;
    /// Tells the stack the headless editor `key` failed, for `why`.
    fn failed(&mut self, key: u64, why: String);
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
            apps.failed(key, why);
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
            // It draws nothing.
            SurfaceSpec {
                format: SurfaceFormat::Rgba8Unorm,
                render: false,
            },
            Rc::default(),
            now,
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

    fn failed(&mut self, key: u64, why: String) {
        let told = crate::stack::reach().headless_failed(key, why);
        be_wasm_ops::guest::spawn(async move {
            // A stack that stopped answering is let go of with its list.
            let _ = told.await;
        });
    }
}

thread_local! {
    static HEADLESS: RefCell<Headless<Embedded>> = RefCell::new(Headless::default());
    /// Which hearing of the list is the one that counts: each new one ends those before it.
    static EPOCH: Cell<u64> = const { Cell::new(0) };
    /// Whether the apps' last frames are still being answered (`frame`).
    static FRAMING: Cell<bool> = const { Cell::new(false) };
}

/// Hears the headless editors the stack wants through `reach` from now on, ending the hearing
/// before and letting go of its apps: those of the list heard through `reach` are spawned anew.
pub(crate) fn hear_through(reach: Reach) {
    let epoch = EPOCH.get() + 1;
    EPOCH.set(epoch);
    HEADLESS.with_borrow_mut(Headless::reset);
    crate::embedded::apps_changed();
    if matches!(reach, Reach::Host) {
        return;
    }
    be_wasm_ops::guest::spawn(async move {
        let mut seen = 0;
        while let Ok(heard) = reach.headless(seen).await {
            if EPOCH.get() != epoch || !crate::stack::reaches_by(&reach) {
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
/// needs to run, answering once each answered. While the frames asked before are still
/// answered it does nothing and answers at once, so a stalled app holds up no more than one.
pub fn frame(now: Duration) -> impl Future<Output = ()> + use<> {
    let framing = FRAMING.replace(true);
    let frames: Vec<Pin<Box<dyn Future<Output = ()>>>> = match framing {
        true => Vec::new(),
        false => HEADLESS
            .with_borrow_mut(|headless| headless.reconcile(&mut Embedding, now))
            .into_iter()
            .map(|app| -> Pin<Box<dyn Future<Output = ()>>> {
                Box::pin(async move { app.frame(now).await })
            })
            .collect(),
    };
    async move {
        if framing {
            return;
        }
        crate::children::All(frames).await;
        FRAMING.set(false);
    }
}

/// The apps running headless editors, which the root's Running Apps panel lists with the rest.
pub fn apps() -> Vec<Embedded> {
    HEADLESS.with_borrow(Headless::apps)
}

#[cfg(test)]
mod tests;
