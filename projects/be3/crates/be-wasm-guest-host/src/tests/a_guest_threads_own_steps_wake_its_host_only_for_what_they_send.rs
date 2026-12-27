use std::sync::{Mutex, atomic::AtomicBool};
use std::time::Duration;

use crate::thread::{self, Runnable, Spawn};

use super::*;

/// How many steps `Working` wakes itself for, one after another, before it answers.
const OWN: usize = 4;

/// A guest that works out what it was sent over steps it wakes itself for, and sends only the
/// answer.
#[derive(Default)]
struct Working {
    left: Option<usize>,
    wake: Arc<Mutex<Option<Wake>>>,
}

impl Runnable for Working {
    type Presented = std::convert::Infallible;

    fn start(&mut self) -> Result<Produced<Self::Presented>, String> {
        Ok(Produced::sent(Vec::new(), StepTime::default()))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Self::Presented>, String> {
        let mut sent = Vec::new();
        if !frames.is_empty() {
            self.left = Some(OWN);
        }
        match self.left {
            Some(0) => {
                self.left = None;
                sent.push(b"worked out".to_vec());
            }
            Some(left) => {
                self.left = Some(left - 1);
                self.wake.lock().unwrap().as_ref().expect("it started")();
            }
            None => {}
        }
        Ok(Produced::sent(sent, StepTime::default()))
    }

    fn on_wake(&self, wake: Wake) {
        *self.wake.lock().unwrap() = Some(wake);
    }

    fn stop_recording(&mut self) {}

    fn stop(&mut self) {}
}

/// How often `Working` woke its host by the time that took in the answer, and whether it was
/// settled then, with the host hearing it out or not.
fn woken(hears: bool) -> usize {
    let wakes = Arc::new(AtomicUsize::new(0));
    let woken = Arc::clone(&wakes);
    let waiting: Arc<AtomicBool> = Arc::default();
    let channel = thread::spawn(
        Spawn {
            name: "working".to_owned(),
            wake: Arc::new(move || {
                woken.fetch_add(1, Ordering::SeqCst);
            }),
            waiting: Arc::clone(&waiting),
            interrupt: Box::new(|| {}),
        },
        || Ok(Working::default()),
    )
    .unwrap();
    let mut worker = Worker::new(channel, waiting).waited_for(Arc::new(AtomicBool::new(hears)));
    let mut heard = |until: &dyn Fn(&mut Worker<_>) -> bool| {
        let deadline = Deadline::after(Duration::from_secs(60));
        while !until(&mut worker) {
            assert_eq!(worker.wait(deadline), Ok(true), "it goes on");
        }
    };
    heard(&|worker| worker.ready());
    heard(&|worker| {
        if worker.queued() == 0 {
            assert_eq!(worker.queue(vec![b"work".to_vec()]), None);
        }
        let answered = worker.take_received() == [b"worked out".to_vec()];
        assert!(answered || !worker.settled(), "its own steps are the work");
        answered
    });
    // Its thread ends only once the last wake was called.
    drop(worker);
    thread::wait_for_workers(Duration::from_secs(10));
    wakes.load(Ordering::SeqCst)
}

/// A guest's thread runs the steps it wakes itself for, and its host is woken for what they send:
/// as it started, and for the answer. Only a host that waits for it to be done with what it was
/// sent is woken as each step ends, which tells it whether another follows.
#[test]
fn a_guest_threads_own_steps_wake_its_host_only_for_what_they_send() {
    assert_eq!(woken(false), 2);
    assert_eq!(woken(true), 2 + OWN);
}
