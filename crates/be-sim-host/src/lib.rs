//! The deterministic test host (plans/a_deterministic_test_host.md, The test host): a root
//! (be-root, or a test's) stepped inline on the test's thread, the instances and apps it spawns
//! stepped in be-sim's rounds, and be-server in process, polled by those rounds over streams in
//! memory, all on one virtual clock that moves only when the test draws a frame. The apps are
//! staged as be-host stages them, from the bundle `BE_BUNDLE` names.
//!
//! A test drives it with drive's commands as calls (guides/running/drive.md), in process: the
//! tree (`tree`), input by target (`click`, `key`, `type_text`), `settle`, `synced`, `offline`,
//! `pause`, `paint` and `frames`, which answer as drive's do, so a host test reads the same under
//! either host (plans/a_deterministic_test_host.md, The surface tests use).
//!
//! What the root may grant its instances: the network, as streams to the server
//! (be-block-client's `net::Native::dialing` `Server::connect`); timers on the virtual clock; the staged
//! apps' type modules; and directories under a temporary directory of the host's own
//! (`granted`), one per name, as be-host grants them under its data directory.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use be_host_server::testing::{Options, Server, Transport};
use be_sim::{Polled, Rounds, Run, Schedule, Stepped};
use be_wasm_root_api::{FrameDone, FrameRequest, WindowSize};
use be_wasm_root_host::Root;

/// How far the virtual clock moves for each frame.
pub const FRAME: Duration = Duration::from_millis(16);

/// What the sandbox says while a compile is in flight (`Server::unsettled`).
const COMPILING: &str = "a compile is under way";

/// The window's own node in its tree, outside every graft's document.
const WINDOW_NODE: be_sdk_api::accesskit::NodeId = be_sdk_api::accesskit::NodeId(0);

/// The document the root's tree is grafted under, as be-host reserves one for it.
const GRAFT: u32 = 1;

/// How many frames `settle`, `wait` and the rest draw at most before they give up: a count, so
/// the bound does not depend on how fast the machine runs them.
const SETTLE_FRAMES: usize = 2_000;

/// How many rounds may run between two frames, past which the host fails: a count, so the bound
/// does not depend on how fast the machine runs them.
const ROUNDS: usize = 10_000;

/// The moment the virtual clock starts at, in milliseconds since the epoch: what the server's
/// time of day and the root's wall clock read at the host's first frame.
pub const STARTS_AT: i64 = 1_750_000_000_000;

/// The window the root draws in: one, of this size, a pixel to a point.
pub const WINDOW: WindowSize = WindowSize {
    width: 1024.0,
    height: 768.0,
    pixels_per_point: 1.0,
};

/// How a test host runs.
#[derive(Clone)]
pub struct Setup {
    /// How each round runs its steps.
    pub run: Run,
    /// Which steps the rounds hold back.
    pub schedule: Schedule,
    /// What the server draws its ids and secrets from.
    pub seed: u64,
    /// The platform's published interfaces the root grants an app whose manifest names them,
    /// as be-host grants them (be-host-blocks' `platform_grant`); none unless set.
    pub platform: Option<be_wasm_root_host::Platform>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            run: Run::OneAtATime,
            schedule: Schedule::Canonical,
            seed: 1,
            platform: None,
        }
    }
}

/// How the block stack's instance the root spawns starts: with the apps staged and the build,
/// on a desktop, at UTC, with no dev workspace.
fn stack_start() -> be_wasm_root_api::StartConfig {
    let (build, apps) = be_host_stack::types::staged_for_instance();
    be_wasm_root_api::StartConfig {
        dev_workspace: None,
        device: be_wasm_stack_api::DeviceClass::Desktop,
        apps,
        build,
        utc_offset: 0,
    }
}

/// The test host: one root, its rounds and the server, on one virtual clock.
pub struct SimHost {
    // Fields drop in order: the root and its instances first, then the server, then the rounds
    // and the runtime they poll, and the directory last.
    root: Root,
    server: Server,
    rounds: Rounds,
    /// What the root said through its host (`be3:root`'s `open-page`), in order.
    pages: Vec<(String, bool)>,
    /// The network the root grants.
    net: be_block_client::net::Native,
    /// The root's tree as its frames described it, placed in the window as be-host grafts it
    /// (`graft`), which drive's `tree` reads.
    tree: beui_core::program::accessibility_dump::AccessibilityDump,
    graft: be_sdk_app_host::accessibility::Graft,
    /// What the stack the root reaches last said of being in step (`stack-state.in-step`), and
    /// whether an ask for its next change is out.
    in_step: Option<be_wasm_root_api::StackInStep>,
    asking_in_step: bool,
    /// The last frame the root drew.
    drawn: Option<FrameDone>,
    /// Whether the rounds after the last frame ran a step.
    stepped_after: bool,
    /// Frames drawn since `frames` last asked.
    frames: u64,
    /// The virtual clock's time since the host started.
    now: Duration,
    /// Told whenever the root is woken (`Root::on_wake`).
    woken: std::sync::mpsc::Receiver<()>,
    /// Where the clock's zero falls on the monotonic clock, which the timers the root grants
    /// read held (`Root::hold_clock`).
    base: Instant,
    directory: Directory,
}

/// The host's own temporary directory, deleted when it goes.
struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl SimHost {
    /// Starts the staged app `app` as the root, as be-host's `--root=APP` does.
    pub fn root(app: &str, setup: Setup) -> Result<Self, String> {
        let rounds = Rounds::scheduled(setup.run, setup.schedule);
        rounds.poll(Polled::new());
        let runtime = rounds.polled().handle().clone();
        let server = Server::with(Options {
            starts_at: Some(STARTS_AT),
            transport: Transport::Memory {
                runtime: runtime.clone(),
                seed: setup.seed,
            },
            ..Options::default()
        });
        let directory =
            Directory(std::env::temp_dir().join(format!("be-sim-host-{}", uuid::Uuid::new_v4())));
        let granted = directory.0.join("granted");
        std::fs::create_dir_all(&granted)
            .map_err(|error| format!("the host's directory could not be made: {error}"))?;

        let dial: be_block_client::Dial = {
            let server = server.clone();
            Arc::new(move || server.connect())
        };
        let net = be_block_client::net::Native::dialing(dial, runtime);
        let root = be_host_runtime::start_root(
            app,
            be_host_runtime::RootStart {
                // A stand-in for the host's device, which takes their work and draws nothing:
                // what the root and its apps paint is asked of them.
                display: Some(wgpu::Device::noop(&wgpu::DeviceDescriptor::default())),
                granted,
                net: Arc::new(net.clone()),
                platform: setup.platform,
                // It has no block stack of its own: the root reaches the one it spawns, which
                // starts with the staged apps, as be-host's does with `STACK_INSTANCE`.
                stack_start: Some(stack_start()),
            },
        )?
        .paced(Arc::new(rounds.clone()));
        // The clock guests read starts where the monotonic clock WASI reads them counts from, so
        // what they read is the virtual clock's time, not the wall's.
        let base = be_wasm_host::Clock::origin();
        // What the root is woken for (an instance's frames, a compile finished), which `frame`
        // waits on while only a compile is in flight.
        let (woke, woken) = std::sync::mpsc::channel();
        root.on_wake(move || {
            let _ = woke.send(());
        });
        let mut host = Self {
            root,
            server,
            rounds,
            pages: Vec::new(),
            net,
            tree: Default::default(),
            graft: be_sdk_app_host::accessibility::Graft::new(GRAFT),
            in_step: None,
            asking_in_step: false,
            drawn: None,
            stepped_after: false,
            frames: 0,
            now: FRAME,
            base,
            woken,
            directory,
        };
        host.root.hold_clock(Some(base + host.now));
        Ok(host)
    }

    /// Draws a frame, moving the virtual clock on by `FRAME` first if `moves`: the root steps
    /// inline, between rounds of its instances and the server's polls, until it answers. The clock
    /// is a stopped one, as `HostTest` stops be-host's: it moves only when asked (`pause`, and
    /// `synced` to the soonest sleep), so nothing fires during a `settle` that would not under
    /// be-host.
    pub fn frame(&mut self, moves: bool) -> Result<FrameDone, String> {
        if !self.asking_in_step {
            let seen = self
                .in_step
                .as_ref()
                .map_or(0, |in_step| in_step.generation);
            self.root.ask_in_step(seen)?;
            self.asking_in_step = true;
        }
        if moves {
            self.now += FRAME;
        }
        self.root.hold_clock(Some(self.base + self.now));
        // The wall clock its instances read (WASI's `REALTIME`, what commits are stamped with) is
        // the virtual one too, from `STARTS_AT`.
        let wall = Duration::from_millis(u64::try_from(STARTS_AT).unwrap_or_default()) + self.now;
        self.root.pin_wall_clock(Some(wall));
        self.rounds.polled().advance_to(self.now);
        let nanos = be_host_runtime::nanos;

        let done = self.root.frame(
            FrameRequest {
                time: nanos(self.now),
                wall_clock: nanos(wall),
                utc_offset: 0,
                preferences: Default::default(),
                window: WINDOW,
                describe: true,
                phone: false,
                held: None,
                presents_late: false,
                clock_stopped: true,
            },
            self.base + self.now + FRAME,
        )?;
        self.pages.extend(self.root.take_pages());
        if let Some(tree) = done
            .accessibility
            .as_deref()
            .and_then(be_sdk_api::ops::decode::<be_sdk_api::accesskit::TreeUpdate>)
        {
            self.graft.update(tree).map_err(|invalid| {
                format!("the root described its window in a tree that is not one: {invalid}")
            })?;
        }
        if self.graft.described() {
            let full = !self.graft.grafted_yet();
            let area = be_lib_geometry::Rect::from_min_size(
                be_lib_geometry::Pos2::ZERO,
                be_lib_geometry::vec2(WINDOW.width, WINDOW.height),
            );
            let grafted = self.graft.grafted(
                be_sdk_app_host::accessibility::Placing {
                    title: None,
                    area,
                    origin: be_lib_geometry::Vec2::ZERO,
                    scale: 1.0,
                },
                true,
                full,
            );
            // The window's own node, which the root's pane hangs under, as be-host's window
            // holds it.
            use be_sdk_api::accesskit;
            let mut window = accesskit::Node::new(accesskit::Role::Window);
            window.set_bounds(accesskit::Rect::new(
                0.0,
                0.0,
                f64::from(WINDOW.width),
                f64::from(WINDOW.height),
            ));
            window.set_children(vec![grafted.root]);
            let mut nodes = grafted.nodes;
            nodes.push((WINDOW_NODE, window));
            self.tree.update(accesskit::TreeUpdate {
                nodes,
                tree: Some(accesskit::Tree::new(WINDOW_NODE)),
                tree_id: accesskit::TreeId::ROOT,
                focus: grafted.focus.unwrap_or(grafted.root),
            });
        }
        if let Some(in_step) = self.root.take_in_step() {
            self.in_step = Some(in_step?);
            self.asking_in_step = false;
        }
        self.frames += 1;
        self.stepped_after = self.run_rounds()?;
        self.drawn = Some(done.clone());
        // A compile finishes on a thread of its own, in its own time, whatever the clock says:
        // while it is all that is in flight, the frame waits for it, so which frame takes in its
        // module does not depend on how fast the machine compiled it.
        if !self.stepped_after && self.root.apps_unsettled() == Some(COMPILING) {
            let _ = self.woken.recv_timeout(be_wasm_guest_host::STEP_TIMEOUT);
        }
        Ok(done)
    }

    /// Runs rounds until none is left to run: what the root's instances do between its frames,
    /// as natively they run on their threads while the host waits for its next frame. What they
    /// produced reaches the root as it steps through the next frame.
    /// Whether they ran a step.
    fn run_rounds(&mut self) -> Result<bool, String> {
        let mut stepped = false;
        for _ in 0..ROUNDS {
            let ran = self.rounds.round()?;
            stepped |= ran > 0;
            if ran == 0 && !self.rounds.wanted() {
                return Ok(stepped);
            }
        }
        Err(format!(
            "the root's instances still had steps to run after {ROUNDS} rounds between two frames"
        ))
    }

    /// Hands the root `events` as the window's input, then settles (drive's input commands).
    pub fn input(&mut self, events: &[be_lib_ui_types::input::Timed]) -> Result<(), String> {
        self.root
            .input(None, be_lib_ui_types::input::encode(events))?;
        self.settle()
    }

    /// Presses and lets go of each chord of `chords`, as drive's `key` takes them
    /// (`ctrl+z Enter shift+Tab`).
    pub fn key(&mut self, chords: &str) -> Result<(), String> {
        use be_lib_ui_types::{
            Key, Modifiers,
            input::{Input, Keystroke},
        };
        let mut events = Vec::new();
        for chord in chords.split_whitespace() {
            let mut modifiers = Modifiers::NONE;
            let mut key = None;
            for name in chord.split('+') {
                match Key::from_name(name).ok_or_else(|| format!("no key is named {name}"))? {
                    Key::Ctrl => modifiers.ctrl = true,
                    Key::Shift => modifiers.shift = true,
                    Key::Alt => modifiers.alt = true,
                    Key::Logo => modifiers.logo = true,
                    named => key = Some(named),
                }
            }
            let key = key.ok_or_else(|| format!("{chord} names no key but modifiers"))?;
            let stroke = |pressed| {
                Input::Key(Keystroke {
                    key: Some(key),
                    pressed,
                    ..Keystroke::default()
                })
                .into()
            };
            let held = modifiers != Modifiers::NONE;
            if held {
                events.push(Input::Modifiers(modifiers).into());
            }
            events.extend([stroke(true), stroke(false)]);
            if held {
                events.push(Input::Modifiers(Modifiers::NONE).into());
            }
        }
        self.input(&events)
    }

    /// Types `text`, as drive's `type` does.
    pub fn type_text(&mut self, text: &str) -> Result<(), String> {
        self.input(&[be_lib_ui_types::input::Input::Text(text.to_owned()).into()])
    }

    /// Presses and lets go of the primary button on `target` (drive's targets: `#TEST_ID`,
    /// `X,Y`, or text in one line of the tree), at the middle of what of it shows.
    pub fn click(&mut self, target: &str) -> Result<(), String> {
        use be_lib_ui_types::input::{Input, PointerButton};
        let at = self.place(target)?.center();
        let button = |pressed| {
            Input::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
            }
            .into()
        };
        self.input(&[Input::PointerMoved(at).into(), button(true), button(false)])
    }

    /// Where `target` shows in the window, in its points (drive's `find`).
    pub fn place(&self, target: &str) -> Result<be_lib_geometry::Rect, String> {
        let rendered = self.tree.rendered();
        let shown = beui_types::target::shown_at(target, rendered.lines())?;
        Ok(be_lib_geometry::Rect::from_min_max(
            be_lib_geometry::pos2(shown.min.x, shown.min.y),
            be_lib_geometry::pos2(shown.max.x, shown.max.y),
        ))
    }

    /// The root's tree as drive's `tree` writes it, one node a line.
    pub fn tree(&self) -> String {
        self.tree.rendered().text().to_owned()
    }

    /// Draws frames until a line of the tree holds `text`, as drive's `wait` does, settling
    /// first.
    pub fn wait(&mut self, text: &str) -> Result<(), String> {
        for _ in 0..SETTLE_FRAMES {
            let rendered = self.tree.rendered();
            if rendered.lines().iter().any(|line| {
                beui_types::target::line_holds(&beui_types::target::TreeLine::text(&**line), text)
            }) {
                return Ok(());
            }
            self.frame(false)?;
        }
        Err(format!(
            "no line of the tree holds {text:?}:\n{}",
            self.tree()
        ))
    }

    /// Draws frames until the root settles, as drive's `settle` does with the clock stopped: a
    /// frame owes no other, the rounds after it ran no step, nothing the root spawned has work
    /// in flight (a compile, frames waiting), and the stack the root reaches is busy with
    /// nothing. The clock does not move.
    pub fn settle(&mut self) -> Result<(), String> {
        for _ in 0..SETTLE_FRAMES {
            let done = self.frame(false)?;
            if done.owes.is_empty() && !self.stepped_after && self.unsettled().is_empty() {
                return Ok(());
            }
        }
        Err(format!(
            "the root did not settle within {SETTLE_FRAMES} frames: it owes {:?}, and {:?}",
            self.drawn
                .as_ref()
                .map(|done| done.owes.clone())
                .unwrap_or_default(),
            self.unsettled()
        ))
    }

    /// Why the root's apps and the stack it reaches are not settled, as be-host's `busy` names
    /// them under a root: an app's work in flight, the stack's busy reasons.
    fn unsettled(&self) -> Vec<String> {
        let mut unsettled: Vec<String> = self
            .root
            .apps_unsettled()
            .map(str::to_owned)
            .into_iter()
            .collect();
        // The awaited ops between them (`Root::awaited`) count once the test host answers the
        // root's calls of its host and the apps' it relays, and one definition of settled serves
        // both hosts (plans/a_deterministic_test_host.md, step 10b).
        unsettled.extend(self.busy());
        unsettled
    }

    /// What the stack the root reaches is busy with, as it last said.
    fn busy(&self) -> Vec<String> {
        self.instance()
            .map(|in_step| in_step.busy.clone())
            .unwrap_or_default()
    }

    /// What the stack's instance the root reaches last said of being in step; none while the root
    /// reaches none.
    fn instance(&self) -> Option<&be_wasm_stack_api::InStep> {
        self.in_step.as_ref()?.instance.as_ref()
    }

    /// Settles, then draws frames until the stack the root reaches has nothing out of step, as
    /// drive's `synced` does (be-host reads the instance's `unsynced`; being connected is
    /// `offline`'s). Fails while the root reaches no stack's instance: it has nothing outside its
    /// window to keep in step with.
    pub fn synced(&mut self) -> Result<(), String> {
        for _ in 0..SETTLE_FRAMES {
            self.settle()?;
            let Some(instance) = self.instance() else {
                return Err(
                    "the root reaches no stack's instance: nothing outside its window keeps in step"
                        .to_owned(),
                );
            };
            if instance.unsynced.is_empty() {
                return Ok(());
            }
            // Quiet but out of step: what it waits on is a timer of its own (a type module's
            // quiet spell, a retry's backoff), which the clock moves to, as drive's `synced`
            // moves a stopped clock to the soonest one.
            let Some(soonest) = self.root.pending_sleeps().into_iter().min() else {
                return Err(format!(
                    "the stack is out of step with no timer to wait for: {:?}",
                    self.instance()
                ));
            };
            self.now = self.now.max(soonest.saturating_duration_since(self.base));
        }
        Err(format!(
            "the stack did not come in step: {:?}",
            self.instance()
        ))
    }

    /// Takes the server away from the root's network, or brings it back (`HostTest::offline`,
    /// `online`): every connection to it is cut and no new one reaches it, while it keeps
    /// running. Taken away, draws frames until the stack the root reaches says it is not
    /// connected, as drive's `offline` waits.
    pub fn offline(&mut self, offline: bool) -> Result<(), String> {
        self.server.offline(offline);
        if !offline {
            return self.settle();
        }
        for _ in 0..SETTLE_FRAMES {
            self.frame(false)?;
            if self.instance().is_some_and(|instance| !instance.connected) {
                return Ok(());
            }
        }
        Err("the stack still says it is connected".to_owned())
    }

    /// Moves the clock on by `time`, a frame at a time, as drive's `pause` does with the clock
    /// stopped.
    pub fn pause(&mut self, time: Duration) -> Result<(), String> {
        let until = self.now + time;
        while self.now < until {
            self.frame(true)?;
        }
        Ok(())
    }

    /// How many frames were drawn since this was last asked, as drive's `frames` counts them.
    pub fn frames(&mut self) -> u64 {
        std::mem::take(&mut self.frames)
    }

    /// What the window paints, as drive's `paint` does under be-host: each surface of the
    /// root's next frame painted, placed where its layer shows it (beui-root-painting).
    pub fn paint(&mut self) -> Result<beui_paint_format::Painting, String> {
        self.root.ask_paintings()?;
        let done = self.frame(false)?;
        let painted = self
            .root
            .take_paintings()
            .ok_or("the root did not answer its paintings with the frame")?;
        let paintings = beui_root_painting::decode("the root", &painted);
        let layers = be_lib_layers::LayerList::decode(&done.layers)
            .map_err(|why| format!("the root's frame is no layer list: {why}"))?;
        let painted: Vec<_> = layers
            .windows
            .into_iter()
            .flat_map(|window| window.layers)
            .filter(|layer| layer.shown)
            .filter_map(|layer| {
                let painting = paintings.get(&beui_root_painting::key(&layer)?)?.clone();
                Some((layer, std::borrow::Cow::Owned(painting)))
            })
            .collect();
        Ok(beui_root_painting::compose(&painted, |_| None))
    }

    /// Draws frames until the root said `page` through its host, up to `frames` of them.
    pub fn wait_page(&mut self, page: &str, frames: usize) -> Result<(), String> {
        for _ in 0..frames {
            if self.said(page) {
                return Ok(());
            }
            self.frame(false)?;
        }
        match self.said(page) {
            true => Ok(()),
            false => {
                let mut stepped = std::collections::BTreeMap::<String, usize>::new();
                for step in self.rounds.trace() {
                    *stepped.entry(step.guest).or_default() += 1;
                }
                Err(format!(
                    "the root did not say {page:?} within {frames} frames; it said {:?}, and its instances stepped {stepped:?}",
                    self.pages
                ))
            }
        }
    }

    /// Whether the root said `page` through its host.
    pub fn said(&self, page: &str) -> bool {
        self.pages.iter().any(|(said, _)| said == page)
    }

    /// What the root said through its host so far, in order.
    pub fn pages(&self) -> &[(String, bool)] {
        &self.pages
    }

    /// The directory the root grants its instances directories under, one per name.
    pub fn granted(&self) -> PathBuf {
        self.directory.0.join("granted")
    }

    /// The host's own directory.
    pub fn directory(&self) -> &Path {
        &self.directory.0
    }

    /// The network the root grants its instances: streams in memory to the server.
    pub fn net(&self) -> &be_block_client::net::Native {
        &self.net
    }

    /// The server in process.
    pub fn server(&self) -> &Server {
        &self.server
    }

    /// The steps the rounds ran so far, in order.
    pub fn trace(&self) -> Vec<Stepped> {
        self.rounds.trace()
    }

    /// The virtual clock's time since the host started.
    pub fn now(&self) -> Duration {
        self.now
    }
}

#[cfg(test)]
mod tests;
