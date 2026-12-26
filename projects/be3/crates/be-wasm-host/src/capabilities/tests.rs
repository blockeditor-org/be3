use std::convert::Infallible;

use be_wasm_ops::{Connection, OpId, Started};

use super::*;

mod a_call_dropped_in_the_step_it_is_answered_reaches_no_spawner;
mod a_call_dropped_runs_no_step_of_its_own;
mod a_step_that_changes_what_granted_interfaces_do_wakes_the_spawner_that_waits;
mod a_step_with_nothing_for_the_guest_runs_none_of_it;

/// A guest that sends nothing and never wakes itself.
struct Quiet;

impl Runnable for Quiet {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        Ok(Produced::sent(Vec::new(), Default::default()))
    }

    fn step(&mut self, _: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        Ok(Produced::sent(Vec::new(), Default::default()))
    }

    fn on_wake(&self, _: Wake) {}

    fn stop_recording(&mut self) {}

    fn stop(&mut self) {}
}

/// An interface whose work is whatever the test sets.
struct Working(Arc<Mutex<Option<&'static str>>>);

impl Interface for Working {
    fn accepts(&self, _: &Started) -> bool {
        false
    }

    fn serves(&self, _: OpId) -> bool {
        false
    }

    fn call(&mut self, _: Started, _: &mut Connection) {}

    fn canceled(&mut self, _: OpId, _: &mut Connection) {}

    fn poll(&mut self, _: &mut Connection) {}

    fn unsettled(&self) -> Option<&'static str> {
        *self.0.lock().unwrap()
    }

    fn holds(&self) -> usize {
        0
    }

    fn regranted(&mut self, _: &Regrant) {}

    fn revoked(&mut self, _: &mut Connection) {}
}
