use be_wasm_capabilities_api::timers::guest::sleep_until;
use be_wasm_ops::{
    OpError, Outcome,
    guest::{Executor, Serve},
};

use super::*;

/// A guest that calls its timers as it starts and drops the call at its next step, before it takes
/// in what that step was handed.
struct Dropping {
    executor: Executor,
    call: Option<Box<dyn std::any::Any>>,
    handed: usize,
}

impl Runnable for Dropping {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        self.call = Some(Box::new(self.executor.enter(|| sleep_until(0))));
        self.step(Vec::new())
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        self.handed += frames.len();
        if self.handed > 0 {
            self.executor.enter(|| self.call = None);
        }
        let mut sent = Vec::new();
        self.executor.step(frames, &mut sent)?;
        Ok(Produced::sent(sent, Default::default()))
    }

    fn take_wake(&mut self) -> bool {
        false
    }

    fn on_wake(&self, _: Wake) {}

    fn stop(&mut self) {}
}

/// A guest cancels a call in the very step that hands it the answer: its own end, which knew the
/// call, takes the cancel, and its spawner, which never heard of the call, is sent no frame.
#[test]
fn a_call_dropped_in_the_step_it_is_answered_reaches_no_spawner() {
    let mut guest = Capable::new(
        Dropping {
            executor: Executor::new(Box::new(|_, _| {
                Serve::Done(Outcome::Err(OpError::Unsupported))
            })),
            call: None,
            handed: 0,
        },
        false,
        Grants::default(),
        Clock::default(),
        Arc::default(),
        Regrants::default(),
    );
    assert_eq!(guest.start().unwrap().outbound, Vec::<Vec<u8>>::new());
    assert_eq!(
        guest.step(Vec::new()).unwrap().outbound,
        Vec::<Vec<u8>>::new()
    );
    assert_eq!(guest.guest.handed, 1, "the step was handed the answer");
    assert!(guest.guest.call.is_none());
}
