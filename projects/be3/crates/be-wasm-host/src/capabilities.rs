//! What a spawner grants a sandbox instance beside its frames: `be3:capabilities` (projects/be3/crates/be-wasm-capabilities-api), answered at the instance's own
//! end of its channel, on its thread, never through the spawner. `Capable` wraps the guest a
//! thread runs: of what the guest sends, the frames of its capability calls go to a host
//! connection of its own and the rest on to the spawner; what those calls answer arrives from
//! other threads (a socket's, a request's, the clock's) into its inbox, which asks the guest's
//! thread for a step of its own (`HostSteps`), so a socket's message wakes the instance at once.
//!
//! Files and randomness are WASI's: a granted directory is preopened as `/data`
//! (`Wasi::app_with_files`), and a staged app's `random_get` already reads the OS.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use crate::Clock;
use be_wasm_capabilities_host::Serving;
pub use be_wasm_capabilities_host::{
    Audio, Interface, MakeInterface, NO_OUTPUT, NOT_GRANTED, Net, NoOutput, Output, OutputEvent,
    OutputEvents, Socket, SocketEvent, SocketEvents,
};
use be_wasm_guest_host::{
    Produced, Wake,
    thread::{HostSteps, Runnable},
};

/// What an instance may do beside its frames. Only a staged app's module may be granted any.
#[derive(Clone, Default)]
pub struct Grants {
    /// The network, as the host reaches it (`Net`).
    pub net: Option<Arc<dyn Net>>,
    /// Sleeping on its host's frame clock, which its WASI monotonic clock reads too.
    pub timers: Option<Clock>,
    /// The device's sound output (`Audio`).
    pub audio: Option<Arc<dyn Audio>>,
    /// A directory preopened to it as `/data`, which must exist.
    pub files: Option<PathBuf>,
    /// Interfaces beside `be3:capabilities` answered at its end as these are, each made on its
    /// thread as it starts (`Interface`): the sandbox, for the block stack's type modules.
    pub interfaces: Vec<MakeInterface>,
}

impl Grants {
    /// Whether it grants nothing.
    pub fn is_empty(&self) -> bool {
        self.net.is_none()
            && self.timers.is_none()
            && self.audio.is_none()
            && self.files.is_none()
            && self.interfaces.is_empty()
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
    pub(crate) fn new(guest: R, grants: Grants, granted: Granted) -> Self {
        // Any grant at all answers every capability call here, refusing those not granted, so
        // none reaches a spawner that may not speak them.
        let serving = (!grants.is_empty()).then(|| {
            Serving::new(be_wasm_capabilities_host::Grants {
                net: grants.net,
                timers: grants
                    .timers
                    .map(|clock| Arc::new(clock) as Arc<dyn be_wasm_capabilities_host::Timers>),
                audio: grants.audio,
                interfaces: grants.interfaces,
            })
        });
        Self {
            guest,
            serving,
            granted,
            changed: false,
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
        Ok(self.produced(produced))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<R::Presented>, String> {
        let frames = match &mut self.serving {
            Some(serving) => {
                let mut answered = serving.take_answers();
                answered.extend(frames);
                answered
            }
            None => frames,
        };
        let produced = self.guest.step(frames)?;
        Ok(self.produced(produced))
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
        if let Some(serving) = &self.serving {
            let stepping = steps.clone();
            serving.set_step(Arc::new(move || {
                stepping.step();
            }));
        }
        self.guest.on_host_steps(steps);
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
