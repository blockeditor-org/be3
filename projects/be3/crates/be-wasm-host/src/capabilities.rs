//! What a spawner grants a sandbox instance beside its frames: `be3:capabilities` (projects/be3/crates/be-wasm-capabilities-api), answered at the instance's own
//! end of its channel, on its thread, never through the spawner. `Capable` wraps the guest a
//! thread runs: of what the guest sends, the frames of its capability calls go to a host
//! connection of its own and the rest on to the spawner; what those calls answer arrives from
//! other threads (a socket's, a request's, the clock's) into its inbox, which asks the guest's
//! thread for a step of its own (`HostSteps`), so a socket's message wakes the instance at once.
//!
//! Files and randomness are WASI's: a granted directory is preopened as `/data`
//! (`Host::with_files`), and a staged app's `random_get` reads the OS (a test's rounds' seed
//! under them, `Pacer::seed`).

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use crate::Clock;
use be_wasm_capabilities_host::Serving;
pub use be_wasm_capabilities_host::{
    Audio, GivenExtension, Interface, MakeInterface, NO_OUTPUT, NOT_GRANTED, Net, NoOutput, Output,
    OutputEvent, OutputEvents, Regrant, Role, Socket, SocketEvent, SocketEvents,
};
use be_wasm_guest_host::{
    Produced, Wake,
    pipe::Crossing,
    thread::{HostSteps, Runnable},
};

/// What an instance may do beside its frames.
#[derive(Clone, Default)]
pub struct Grants {
    /// The network, as the host reaches it (`Net`).
    pub net: Option<Arc<dyn Net>>,
    /// Sleeping on its host's frame clock (`sandbox::Config::clock`).
    pub timers: bool,
    /// The device's sound output (`Audio`).
    pub audio: Option<Arc<dyn Audio>>,
    /// A directory preopened to it as `/data`, which must exist.
    pub files: Option<PathBuf>,
    /// The sandbox, answered at its end as these are, made on its thread as it starts.
    pub sandbox: Option<MakeInterface>,
    /// The platform's extensions, each by its name, answered as the sandbox is.
    pub extensions: Vec<(String, MakeInterface)>,
}

/// What a running instance's grants change by (`sandbox::Instance::regrant`), which its thread
/// takes at its next step, asked for as each is given.
#[derive(Clone, Default)]
pub(crate) struct Regrants(Arc<Mutex<Pending>>);

#[derive(Default)]
struct Pending {
    /// Each with how many frames the instance was sent before it: it takes effect once the
    /// instance stepped on those, before any sent after.
    changes: Vec<(u64, Regrant)>,
    /// What asks the instance's thread for a step, once it can step.
    step: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Regrants {
    pub(crate) fn push(&self, after: u64, regrant: Regrant) {
        let step = {
            let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            pending.changes.push((after, regrant));
            pending.step.clone()
        };
        if let Some(step) = step {
            step();
        }
    }

    /// Those due once the instance stepped on `seen` frames, in the order given.
    fn take(&self, seen: u64) -> Vec<Regrant> {
        let mut pending = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = pending
            .changes
            .iter()
            .position(|(after, _)| *after > seen)
            .unwrap_or(pending.changes.len());
        pending
            .changes
            .drain(..at)
            .map(|(_, regrant)| regrant)
            .collect()
    }

    fn set_step(&self, step: Arc<dyn Fn() + Send + Sync>) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).step = Some(step);
    }
}

impl Grants {
    /// Whether it grants nothing.
    pub fn is_empty(&self) -> bool {
        self.net.is_none()
            && !self.timers
            && self.audio.is_none()
            && self.files.is_none()
            && self.sandbox.is_none()
            && self.extensions.is_empty()
    }
}

/// A guest run with what its spawner granted it: its capability calls are answered here, on its
/// own thread, and only its other frames reach the spawner. One granted nothing passes everything
/// through.
pub(crate) struct Capable<R> {
    guest: R,
    serving: Option<Serving>,
    /// What its interfaces are doing, as of its latest step, for its spawner's thread.
    granted: Granted,
    /// Whether that changed in a step whose end has not been reported yet (`take_wake`).
    changed: bool,
    /// What its grants change by while it runs.
    regrants: Regrants,
    /// What asks its thread for a step of its own, once it can step.
    step: Option<Arc<dyn Fn() + Send + Sync>>,
    /// How many of its spawner's frames it stepped on.
    seen: u64,
}

/// What an instance's granted interfaces are doing, written on its thread as each step ends and
/// read on its spawner's. It is written before the step's end is reported, and an interface
/// whose work ends asks for a step, which writes it again.
pub(crate) type Granted = Arc<Mutex<Interfaces>>;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Interfaces {
    /// Why they have work left (`Interface::unsettled`), or answers wait for the instance.
    pub(crate) unsettled: Option<&'static str>,
    /// The resources they hold for it (`Interface::holds`).
    pub(crate) holds: usize,
}

impl<R> Capable<R> {
    pub(crate) fn new(
        guest: R,
        grants: Grants,
        clock: Clock,
        granted: Granted,
        regrants: Regrants,
    ) -> Self {
        // Any grant at all answers every capability call here, refusing those not granted, so
        // none reaches a spawner that may not speak them.
        let serving = (!grants.is_empty()).then(|| {
            Serving::new(be_wasm_capabilities_host::Grants {
                net: grants.net,
                timers: grants
                    .timers
                    .then(|| Arc::new(clock) as Arc<dyn be_wasm_capabilities_host::Timers>),
                audio: grants.audio,
                sandbox: grants.sandbox,
                extensions: grants.extensions,
            })
        });
        Self {
            guest,
            serving,
            granted,
            changed: false,
            regrants,
            step: None,
            seen: 0,
        }
    }

    /// Takes in what its grants changed by since its last step: an instance granted nothing so
    /// far answers its capability calls here from now on.
    fn take_regrants(&mut self) {
        let changes = self.regrants.take(self.seen);
        if changes.is_empty() {
            return;
        }
        let step = self.step.clone();
        let serving = self.serving.get_or_insert_with(|| {
            let serving = Serving::new(be_wasm_capabilities_host::Grants::default());
            if let Some(step) = step {
                serving.set_step(step);
            }
            serving
        });
        for change in changes {
            serving.regrant(change);
        }
    }

    fn produced<P>(&mut self, mut produced: Produced<P>) -> Produced<P> {
        if let Some(serving) = &mut self.serving {
            produced.outbound = serving.route(std::mem::take(&mut produced.outbound));
            let now = Interfaces {
                unsettled: serving.unsettled(),
                holds: serving.holds(),
            };
            let mut granted = self.granted.lock().unwrap_or_else(PoisonError::into_inner);
            self.changed |= *granted != now;
            *granted = now;
        }
        produced
    }
}

impl<R: Runnable> Runnable for Capable<R> {
    type Presented = R::Presented;

    fn start(&mut self) -> Result<Produced<R::Presented>, String> {
        let produced = self.guest.start()?;
        self.take_regrants();
        Ok(self.produced(produced))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<R::Presented>, String> {
        self.take_regrants();
        let sent = frames.len() as u64;
        let frames = match &mut self.serving {
            Some(serving) => {
                let mut answered = serving.take_answers();
                answered.extend(frames);
                answered
            }
            None => frames,
        };
        let produced = self.guest.step(frames)?;
        // Its calls of the step are taken first; what was given after its frames takes effect
        // then, before those sent after them.
        let produced = self.produced(produced);
        self.seen += sent;
        self.take_regrants();
        Ok(produced)
    }

    /// A step that changed what its interfaces are doing wakes the spawner, which reads it, even
    /// when the step sent nothing (a quiet `Event::Ran` otherwise wakes no one).
    fn take_wake(&mut self) -> bool {
        self.guest.take_wake() | std::mem::take(&mut self.changed)
    }

    fn on_wake(&self, wake: Wake) {
        self.guest.on_wake(wake);
    }

    fn on_host_steps(&mut self, steps: HostSteps) {
        let stepping = steps.clone();
        let step: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            stepping.step();
        });
        if let Some(serving) = &self.serving {
            serving.set_step(Arc::clone(&step));
        }
        self.regrants.set_step(Arc::clone(&step));
        self.step = Some(step);
        self.guest.on_host_steps(steps);
    }

    fn take_crossing(&mut self) -> Crossing {
        self.serving
            .as_mut()
            .map(Serving::take_crossing)
            .unwrap_or_default()
    }

    fn stop(&mut self) {
        // Dropping the sockets closes them, and a sleep that fires later finds no step to ask.
        self.serving = None;
        *self.granted.lock().unwrap_or_else(PoisonError::into_inner) = Interfaces::default();
        self.guest.stop();
    }
}

#[cfg(test)]
mod tests;
