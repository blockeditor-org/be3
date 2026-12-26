use be_wasm_capabilities_api::timers::guest::sleep_until;
use be_wasm_ops::{
    OpError, Outcome,
    guest::{Executor, Serve},
};

use super::*;

/// A guest that starts a sleep as it starts, drops it at its first step, and counts its steps.
struct Dropping {
    executor: Executor,
    call: Option<Box<dyn std::any::Any>>,
    steps: usize,
    handed: usize,
}

impl Runnable for Dropping {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        self.call = Some(Box::new(self.executor.enter(|| sleep_until(u64::MAX))));
        let mut sent = Vec::new();
        self.executor.step(Vec::new(), &mut sent)?;
        Ok(Produced::sent(sent, Default::default()))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        self.steps += 1;
        self.handed += frames.len();
        self.executor.enter(|| self.call = None);
        let mut sent = Vec::new();
        self.executor.step(Vec::new(), &mut sent)?;
        Ok(Produced::sent(sent, Default::default()))
    }

    fn on_wake(&self, _: Wake) {}

    fn stop_recording(&mut self) {}

    fn stop(&mut self) {}
}

/// A guest that moves its timer cancels a sleep each time: that the canceled one ended waits for
/// a step the guest takes anyway, though its interfaces ask for one of their own meanwhile.
#[test]
fn a_call_dropped_runs_no_step_of_its_own() {
    let mut guest = Capable::new(
        Dropping {
            executor: Executor::new(Box::new(|_, _| {
                Serve::Done(Outcome::Err(OpError::Unsupported))
            })),
            call: None,
            steps: 0,
            handed: 0,
        },
        false,
        Grants {
            timers: true,
            ..Grants::default()
        },
        Clock::default(),
        (Arc::default(), Arc::default()),
        Regrants::default(),
    );
    guest.start().unwrap();
    guest.step(vec![vec![0]]).unwrap();
    assert_eq!((guest.guest.steps, guest.guest.handed), (1, 1));
    guest.step(Vec::new()).unwrap();
    assert_eq!((guest.guest.steps, guest.guest.handed), (1, 1));
    guest.step(vec![vec![0]]).unwrap();
    assert_eq!(
        (guest.guest.steps, guest.guest.handed),
        (2, 3),
        "the next step it takes brings that the sleep ended"
    );
}
