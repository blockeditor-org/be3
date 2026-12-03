//! The editors the block stack's instance wants run with no view (`be3:stack`'s `headless`):
//! the host components of the blocks this device hosts (guides/blocks/hosted.md, "Hosting").
//! The root spawns each one's app (`Embedded::spawn_app`, asked for no screens), has the stack
//! open it there (`Embedded::open_headless`), paces it with its own frames (`frame`), and lets
//! go of it once the stack lists it no more, which stops its app. A root that reaches the stack
//! through its host runs none: the host runs its own until the root always reaches the instance
//! (plans/host_as_platform_adapter.md, 5g6).

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    rc::Rc,
    time::Duration,
};

use be_sdk_api::{SurfaceFormat, SurfaceSpec};
use be_wasm_stack_api::HeadlessEditor;

use crate::embedded::Embedded;
use crate::stack::Reach;

thread_local! {
    /// The headless editors the stack lists now, as last heard.
    static WANTED: RefCell<Vec<HeadlessEditor>> = const { RefCell::new(Vec::new()) };
    /// The app running each, by its key.
    static RUNNING: RefCell<BTreeMap<u64, Embedded>> = const { RefCell::new(BTreeMap::new()) };
    /// Which hearing of the list is the one that counts: each new one ends those before it.
    static EPOCH: Cell<u64> = const { Cell::new(0) };
}

/// Hears the headless editors the stack wants through `reach` from now on, ending the hearing
/// before: the apps of the list heard before stop at the next frame, as the list now is empty
/// until heard again.
pub(crate) fn hear_through(reach: Reach) {
    let epoch = EPOCH.get() + 1;
    EPOCH.set(epoch);
    WANTED.set(Vec::new());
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
            WANTED.set(heard.editors);
            // The root frames again, which spawns and lets go of their apps.
            crate::embedded::apps_changed();
        }
    });
}

/// Spawns the app of each headless editor the stack lists that runs none yet, at the frame
/// clock's `now`, having the stack open the editor in it, and lets go of the apps of those it
/// lists no more; then asks each app for a frame (`Embedded::frame`), which it needs to run,
/// answering once each answered.
pub fn frame(now: Duration) -> impl Future<Output = ()> + use<> {
    let wanted = WANTED.with_borrow(Clone::clone);
    let apps: Vec<Embedded> = RUNNING.with_borrow_mut(|running| {
        running.retain(|key, _| wanted.iter().any(|editor| editor.key == *key));
        for editor in &wanted {
            if running.contains_key(&editor.key) {
                continue;
            }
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
                if let Err(why) = opening.open_headless(key).await {
                    opening.stop(why);
                }
            });
            running.insert(editor.key, app);
        }
        running.values().cloned().collect()
    });
    let frames: Vec<Pin<Box<dyn Future<Output = ()>>>> = apps
        .into_iter()
        .map(|app| -> Pin<Box<dyn Future<Output = ()>>> {
            Box::pin(async move { app.frame(now).await })
        })
        .collect();
    crate::children::All(frames)
}

/// The apps running headless editors, which the root's Running Apps panel lists with the rest.
pub fn apps() -> Vec<Embedded> {
    RUNNING.with_borrow(|running| running.values().cloned().collect())
}
