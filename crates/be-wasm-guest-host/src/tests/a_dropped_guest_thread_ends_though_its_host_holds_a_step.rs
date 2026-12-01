use std::sync::{Mutex, atomic::AtomicBool};
use std::time::Duration;

use crate::thread::{self, HostSteps, Runnable, Spawn};

use super::*;

/// A guest that keeps its host's steps, as a granted instance's host does, and says when it
/// stopped.
struct Keeping {
    steps: Arc<Mutex<Option<HostSteps>>>,
    stopped: Arc<AtomicBool>,
}

impl Runnable for Keeping {
    type Presented = std::convert::Infallible;

    fn start(&mut self) -> Result<Produced<Self::Presented>, String> {
        Ok(Produced::sent(Vec::new(), StepTime::default()))
    }

    fn step(&mut self, _: Vec<Vec<u8>>) -> Result<Produced<Self::Presented>, String> {
        Ok(Produced::sent(Vec::new(), StepTime::default()))
    }

    fn take_wake(&mut self) -> bool {
        false
    }

    fn on_wake(&self, _: Wake) {}

    fn on_host_steps(&mut self, steps: HostSteps) {
        *self.steps.lock().unwrap() = Some(steps);
    }

    fn stop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
    }
}

#[test]
fn a_dropped_guest_thread_ends_though_its_host_holds_a_step() {
    let steps = Arc::new(Mutex::new(None));
    let stopped = Arc::new(AtomicBool::new(false));
    let guest = Keeping {
        steps: Arc::clone(&steps),
        stopped: Arc::clone(&stopped),
    };
    let channel = thread::spawn(
        Spawn {
            name: "keeping".to_owned(),
            wake: Arc::new(|| {}),
            waiting: Arc::default(),
            interrupt: Box::new(|| {}),
        },
        move || Ok(guest),
    )
    .unwrap();
    let mut worker = Worker::new(channel, Arc::default());
    while !worker.ready() {
        assert!(worker.poll().is_none());
    }
    assert!(
        steps.lock().unwrap().is_some(),
        "the guest holds its host's steps"
    );
    drop(worker);
    thread::wait_for_workers(Duration::from_secs(10));
    assert!(
        stopped.load(Ordering::SeqCst),
        "the thread ran the guest's stop and ended, rather than waiting for an order forever"
    );
}
