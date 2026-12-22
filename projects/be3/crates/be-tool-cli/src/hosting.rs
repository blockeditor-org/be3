//! Hosts a block with no window (`be BLOCK host`, projects/be3/guides/apps/runtime.md,
//! "Headless"): runs be-root without a UI, as be-host runs it with one, and hands it the block
//! as its task (`host.task`). The stack's instance the root spawns signs in as the account and
//! runs the host component of the app whose manifest's `hosts` names the block's type whenever
//! no other device hosts it. The apps are staged beside `be`, or downloaded from a deployed
//! `be`'s release (`crate::release`).

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use be_wasm_password::Password;
use be_wasm_root_api::{FrameRequest, ShownWindow, TaskSaid, WindowSize};
use be_wasm_root_host::Root;
use be_wasm_stack_api::HostTask;
use uuid::Uuid;

/// How long a frame of the root waits for the apps it frames.
const FRAME: Duration = Duration::from_millis(16);

/// How long a host that stops waits for its component to end and what it wrote to be saved:
/// longer than the root waits for the one and the stack for the other.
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

/// be-root hosting a block, on the thread that started it.
pub struct Hosting {
    root: Root,
    woken: mpsc::Receiver<Woken>,
    wake: mpsc::Sender<Woken>,
    data_reads: be_host_root::DataReads,
}

impl Hosting {
    /// Starts be-root to do `task`, the directories it grants what it spawns kept under
    /// `data_dir`, with the apps read as `crate::release::serve` set discovery up to.
    pub fn start(task: &HostTask, data_dir: &std::path::Path) -> Result<Self, String> {
        hosted_by_an_app(Uuid::from_bytes(task.block_type))?;
        be_host_staged::discovery::runs_only(|app| app.root || app.stack || !app.hosts.is_empty());
        let (_, apps) = be_host_staged::staged_for_instance();
        // Its own build, which the server is greeted with: a deployed `be` reads its release's
        // apps, never its metadata.
        let build = be_lib_build_id::metadata()?.for_be();
        let root = be_host_root::start_root(
            be_host_root::BE_ROOT,
            be_host_root::RootStart {
                display: None,
                granted: data_dir.join(be_host_root::GRANTED_FILES),
                net: Arc::new(be_lib_net::Native::default()),
                audio: None,
                platform: None,
                stack_start: Some(be_wasm_root_api::StackStart {
                    dev_workspace: None,
                    device: be_wasm_root_api::DeviceClass::Desktop,
                    desktop: false,
                    device_name: "be".to_owned(),
                    apps,
                    build: Some(build),
                    utc_offset: be_host_base::platform::utc_offset(),
                }),
                warm_apps: Vec::new(),
                kept: Vec::new(),
            },
        )?
        .in_background()
        .with_task(Password::new(be_wasm_ops::wire::encode::<
            be_wasm_ops::wire::Schema,
            _,
        >(task)));
        let (wake, woken) = mpsc::channel();
        let wakes = wake.clone();
        root.on_wake(move || {
            let _ = wakes.send(Woken::Root);
        });
        Ok(Self {
            root,
            woken,
            wake,
            data_reads: Default::default(),
        })
    }

    pub fn stopper(&self) -> Stopper {
        Stopper(self.wake.clone())
    }

    /// Hosts the block until its `Stopper` stops it, or the root says why it does so no more,
    /// answering that. Either way it has the root end first, and answers too what of the
    /// component's changes is not kept. `told` hears how it stands and what happens meanwhile.
    pub fn run(mut self, told: impl FnMut(&str)) -> Result<(), String> {
        let hosted = self.host(told);
        drop(self);
        be_wasm_guest_host::thread::wait_for_workers(ENDS_WITHIN);
        be_wasm_host::persist();
        hosted
    }

    fn host(&mut self, mut told: impl FnMut(&str)) -> Result<(), String> {
        let mut failed: Option<String> = None;
        // Once it stops, when it waits for the root to end no longer.
        let mut ends_by: Option<Instant> = None;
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
                        failed.get_or_insert(why);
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
            if stops && ends_by.is_none() {
                ends_by = Some(Instant::now() + SAVES_WITHIN);
                self.root.end_task();
            }
        };
        match [failed, unkept].into_iter().flatten().collect::<Vec<_>>() {
            why if why.is_empty() => Ok(()),
            why => Err(why.join("; ")),
        }
    }

    /// Steps the root through the frame of `now`, answering when it wants the next.
    fn frame(&mut self, now: Instant) -> Result<Option<Instant>, String> {
        let wake = self.wake.clone();
        self.data_reads.relay(&mut self.root, move || {
            let _ = wake.send(Woken::Root);
        });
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
                utc_offset: be_host_base::platform::utc_offset(),
                preferences: Vec::new(),
                // It shows none, but lays out the host's own all the same.
                windows: vec![ShownWindow {
                    window: None,
                    size: WindowSize {
                        width: 1.0,
                        height: 1.0,
                        pixels_per_point: 1.0,
                    },
                }],
                reports: Vec::new(),
                describe: false,
                held: None,
                presents_late: false,
                clock_stopped: false,
                host_popups: Vec::new(),
            },
            now + FRAME,
        )?;
        Ok(done.next.map(|at| origin + Duration::from_nanos(at)))
    }
}

/// Refuses a `block_type` no app's manifest names a host component of (`hosts`).
fn hosted_by_an_app(block_type: Uuid) -> Result<(), String> {
    let hosted = crate::apps::found()
        .manifests()
        .iter()
        .flat_map(|manifest| &manifest.hosts)
        .any(|host| Uuid::from_bytes(host.edits) == block_type);
    match hosted {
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
