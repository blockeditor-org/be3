//! Runs an app on a block with no window (projects/be3/guides/apps/runtime.md, "Headless"): runs
//! be-root without a UI, as be-host runs it with one, and hands it the block as its task
//! (`host.task`). The stack's instance the root spawns signs in as the account. To host the block
//! (`be BLOCK host`) it runs the host component of the app whose manifest's `hosts` names the
//! block's type whenever no other device hosts it; for a command (`be BLOCK ARGUMENTS`) it runs
//! the commands of the app of that type once, as the program `be` is. The apps are staged beside
//! `be`, or downloaded from a deployed `be`'s release (`crate::release`).

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use be_wasm_password::Password;
use be_wasm_root_api::{FrameRequest, ShownWindow, TaskSaid, WindowSize};
use be_wasm_root_host::Root;
use be_wasm_stack_api::{Does, Task};
use uuid::Uuid;

/// How long a frame of the root waits for the apps it frames.
const FRAME: Duration = Duration::from_millis(16);

/// How long a host that stops waits for its component to end and what it wrote to be saved:
/// longer than the root waits for the one and the stack for the other. What commands wrote takes as
/// long as the server goes on taking it, which the root waits for itself.
const SAVES_WITHIN: Duration = Duration::from_secs(15);

/// How long it waits for the root's instances to end once it let go of the root.
const ENDS_WITHIN: Duration = Duration::from_secs(2);

/// What wakes a `Hosting` that waits between the root's frames.
enum Woken {
    Root,
    Stop,
}

/// Asks a `Hosting` to stop, from any thread.
#[derive(Clone)]
pub struct Stopper(mpsc::Sender<Woken>);

impl Stopper {
    pub fn stop(&self) {
        // One that ended already has stopped.
        let _ = self.0.send(Woken::Stop);
    }
}

/// be-root doing a task, on the thread that started it.
pub struct Hosting {
    root: Root,
    /// The program a task runs the commands of an app as.
    process: Option<be_wasm_host::Process>,
    woken: mpsc::Receiver<Woken>,
    wake: mpsc::Sender<Woken>,
}

impl Hosting {
    /// Starts be-root to do `task`, the directories it grants what it spawns kept under
    /// `data_dir`, with the root and the apps read as `crate::release::serve` said. Commands are
    /// given `arguments`, and reach the server with posts alone, as `be` itself does; a host takes
    /// a live connection.
    pub fn start(
        task: &Task,
        arguments: Vec<String>,
        data_dir: &std::path::Path,
    ) -> Result<Self, String> {
        let (process, net): (_, Arc<dyn be_wasm_capabilities_api::host::Net>) = match task.does {
            Does::Host => {
                hosted_by_an_app(task.block_type)?;
                (None, Arc::new(be_lib_net::Native::default()))
            }
            Does::Command => {
                let typed = std::iter::once("be".to_owned()).chain(arguments);
                (
                    Some(be_wasm_host::Process::new(typed.collect())),
                    Arc::new(be_block_client::Posts::to(
                        &task.server,
                        tokio::runtime::Handle::current(),
                    )),
                )
            }
        };
        let root = be_host_root::start_root(
            be_host_root::BE_ROOT,
            be_host_root::RootStart {
                display: be_wasm_host::Display::none("`be` draws nothing".to_owned()),
                granted: data_dir.join(be_host_root::GRANTED_FILES),
                clock: be_wasm_host::Clock::default(),
                net,
                audio: Arc::new(be_wasm_host::capabilities::NoOutput),
                platform: Arc::new(|_, _, _| None),
                recorder: None,
                device: be_wasm_root_api::Device {
                    name: "be".to_owned(),
                    ..Default::default()
                },
                arguments: Default::default(),
                process: process.clone(),
                warm_apps: Vec::new(),
                kept: Vec::new(),
            },
        )?
        .in_background()
        .with_task(Password::new(be_wasm_ops::Carried::of(task).to_vec()));
        let (wake, woken) = mpsc::channel();
        let wakes = wake.clone();
        root.on_wake(move || {
            let _ = wakes.send(Woken::Root);
        });
        Ok(Self {
            root,
            process,
            woken,
            wake,
        })
    }

    pub fn stopper(&self) -> Stopper {
        Stopper(self.wake.clone())
    }

    /// Does the task until its `Stopper` stops it, the program it runs exits, answering with what
    /// code, or the root says why it goes on no more, answering that. Either way it has the root
    /// end first, and answers too what of the app's changes is not kept. `told` hears how it
    /// stands and what happens meanwhile.
    pub fn run(mut self, told: impl FnMut(&str)) -> Result<Option<i32>, String> {
        let hosted = self.host(told);
        drop(self);
        be_wasm_guest_host::thread::wait_for_workers(ENDS_WITHIN);
        be_wasm_host::persist();
        hosted
    }

    fn host(&mut self, mut told: impl FnMut(&str)) -> Result<Option<i32>, String> {
        let mut failed: Option<String> = None;
        // Once it stops, when it waits for the root to end no longer.
        let mut ends_by: Option<Instant> = None;
        let mut ending = false;
        let unkept = loop {
            let next = match self.frame(Instant::now()) {
                Ok(next) => next,
                Err(why) => {
                    break Some(format!(
                        "the last changes may be lost, as be-root stopped: {why}"
                    ));
                }
            };
            let mut stops = false;
            let mut ended = None;
            for said in self.root.take_task_said() {
                match said {
                    TaskSaid::Stands(said) | TaskSaid::Told(said) => told(&said),
                    TaskSaid::Failed(why) => {
                        // A program that exited ended as it meant to, and one asked to stop may
                        // wait for what never comes.
                        let meant = self.exited().is_some() || (ending && self.process.is_some());
                        if !meant {
                            failed.get_or_insert(why);
                        }
                        stops = true;
                    }
                    TaskSaid::Ended(kept) => ended = Some(kept),
                }
            }
            if let Some(kept) = ended {
                break kept.err();
            }
            if ends_by.is_some_and(|by| Instant::now() >= by) {
                break Some(format!(
                    "the last changes may be lost: they were not saved within {} seconds",
                    SAVES_WITHIN.as_secs()
                ));
            }
            if !stops {
                let until = [next, ends_by].into_iter().flatten().min();
                let woken = match until {
                    Some(until) => self
                        .woken
                        .recv_timeout(until.saturating_duration_since(Instant::now())),
                    // It holds a sender itself, so the channel stays open.
                    None => self.woken.recv().map_err(Into::into),
                };
                stops = woken
                    .into_iter()
                    .chain(self.woken.try_iter())
                    .filter(|woken| matches!(woken, Woken::Stop))
                    .count()
                    > 0;
            }
            if stops && !ending {
                ending = true;
                ends_by = (self.process.is_none()).then(|| Instant::now() + SAVES_WITHIN);
                self.root.end_task();
            }
        };
        match [failed, unkept].into_iter().flatten().collect::<Vec<_>>() {
            why if why.is_empty() => Ok(self.exited()),
            why => Err(why.join("; ")),
        }
    }

    /// The code the program of its task exited with, once it did.
    fn exited(&self) -> Option<i32> {
        self.process.as_ref()?.exited()
    }

    /// Steps the root through the frame of `now`, answering when it wants the next.
    fn frame(&mut self, now: Instant) -> Result<Option<Instant>, String> {
        let origin = be_wasm_host::Clock::origin();
        let nanos = |time: Duration| u64::try_from(time.as_nanos()).unwrap_or(u64::MAX);
        let done = self.root.frame(
            FrameRequest {
                time: nanos(now.saturating_duration_since(origin)),
                wall_clock: nanos(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default(),
                ),
                utc_offset: be_lib_window_services::time_zone::utc_offset(),
                device: Default::default(),
                // It shows none, but lays out the host's own all the same.
                windows: vec![ShownWindow {
                    window: None,
                    size: WindowSize {
                        width: 1.0,
                        height: 1.0,
                        pixels_per_point: 1.0,
                    },
                    safe_area: Default::default(),
                }],
                reports: Vec::new(),
                held: None,
                presents_late: false,
                clock_stopped: false,
                host_popups: Vec::new(),
                displays: Vec::new(),
            },
            now + FRAME,
        )?;
        Ok(done.next.map(|at| origin + Duration::from_nanos(at)))
    }
}

/// Refuses a `block_type` no app's manifest names a host component of (`hosts`).
fn hosted_by_an_app(block_type: Uuid) -> Result<(), String> {
    match crate::apps::hosts(block_type) {
        true => Ok(()),
        false => Err(format!(
            "no app of this build hosts blocks of type {block_type}: a be built here has \
             only the apps staged beside it (`./scripts/buck run //projects/be3/crates/be-tool-cli:dev`, \
             with `-c be3.apps=NAME,...` for more), and a deployed one its release's"
        )),
    }
}

#[cfg(test)]
mod tests;
