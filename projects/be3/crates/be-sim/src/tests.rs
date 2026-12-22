use std::{
    convert::Infallible,
    sync::{Arc, atomic::AtomicBool},
};

use be_wasm_guest_host::{
    Produced, StepTime, Wake, Worker,
    thread::{Runnable, Spawn, Threaded, paced, spawn},
};

use super::*;

mod a_frames_end_keeps_its_holds_within_it_only_when_asked_and_a_seed_gives_frames_deadlines;
mod a_guest_a_paced_guest_spawns_steps_in_the_same_rounds;
mod a_held_call_reaches_its_spawner_rounds_late_and_a_seeds_holds_give_its_run_again;
mod a_round_polls_its_tokio_runtime_until_nothing_is_ready_on_a_clock_it_moves;
mod advancing_the_clock_fires_each_timer_at_its_own_moment;
mod guests_on_their_threads_give_the_same_trace_one_at_a_time_and_in_parallel;

/// The method the caller's calls are of, of no interface the test lists: named in hex.
pub(crate) const METHOD: be_wasm_ops::MethodId = 0x7777;

/// A guest that starts a call of `METHOD` in each step, its start among them.
struct Caller(pub(crate) be_wasm_ops::OpId);

impl Caller {
    fn call(&mut self) -> Produced<Infallible> {
        self.0 += 1;
        let frame = be_wasm_ops::encode_frame(&be_wasm_ops::Frame::Start {
            op: self.0,
            parent: None,
            method: METHOD,
            standing: false,
            args: Vec::new(),
        });
        Produced::sent(vec![frame], StepTime::default())
    }
}

impl Runnable for Caller {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        Ok(self.call())
    }

    fn step(&mut self, _frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        Ok(self.call())
    }

    fn take_wake(&mut self) -> bool {
        false
    }

    fn on_wake(&self, _wake: Wake) {}

    fn stop(&mut self) {}
}

/// A caller spawned under whatever paces this thread, by `name`.
fn caller(name: &str) -> Worker<Threaded<Infallible>> {
    let waiting = Arc::new(AtomicBool::new(false));
    let channel = spawn(
        Spawn {
            name: name.to_owned(),
            wake: Arc::new(|| {}),
            waiting: Arc::clone(&waiting),
            interrupt: Box::new(|| {}),
        },
        || Ok(Caller(0)),
    )
    .expect("the guest's thread starts");
    Worker::new(channel, waiting)
}

/// A guest that answers each frame it is handed with its name and the frame, and sometimes
/// sleeps a little first, so its thread finishes at a different moment each run.
struct Teller {
    name: String,
    turn: u64,
}

impl Runnable for Teller {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        Ok(Produced::sent(
            vec![format!("{} started", self.name).into_bytes()],
            StepTime::default(),
        ))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        self.turn += 1;
        // Timing that differs from run to run, which must change nothing the rounds deliver.
        let jitter = (std::process::id() as u64 ^ self.turn ^ nanos()) % 3;
        std::thread::sleep(std::time::Duration::from_micros(jitter * 200));
        let outbound = frames
            .into_iter()
            .map(|frame| {
                let mut told = format!("{}:", self.name).into_bytes();
                told.extend(frame.iter().rev().take(24).rev());
                told
            })
            .collect();
        Ok(Produced::sent(outbound, StepTime::default()))
    }

    fn take_wake(&mut self) -> bool {
        false
    }

    fn on_wake(&self, _wake: Wake) {}

    fn stop(&mut self) {}
}

fn nanos() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos() as u64)
}

/// A guest spawned under whatever paces this thread.
fn teller(name: &str) -> Worker<Threaded<Infallible>> {
    let waiting = Arc::new(AtomicBool::new(false));
    let owned = name.to_owned();
    let channel = spawn(
        Spawn {
            name: name.to_owned(),
            wake: Arc::new(|| {}),
            waiting: Arc::clone(&waiting),
            interrupt: Box::new(|| {}),
        },
        move || {
            Ok(Teller {
                name: owned,
                turn: 0,
            })
        },
    )
    .expect("the guest's thread starts");
    Worker::new(channel, waiting)
}

/// A guest that spawns a guest of its own as it starts, on its own thread, and hands it every
/// frame it is handed, answering with what that guest answered, a step later.
struct Spawner {
    child: Option<Worker<Threaded<Infallible>>>,
}

impl Runnable for Spawner {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        self.child = Some(teller("child"));
        Ok(Produced::sent(Vec::new(), StepTime::default()))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        let child = self.child.as_mut().expect("it started");
        if let Some(failure) = child.poll() {
            return Err(failure);
        }
        let answered = child.take_received();
        if let Some(failure) = child.queue(frames) {
            return Err(failure);
        }
        Ok(Produced::sent(answered, StepTime::default()))
    }

    fn take_wake(&mut self) -> bool {
        false
    }

    fn on_wake(&self, _wake: Wake) {}

    fn stop(&mut self) {}
}

/// A spawner spawned under whatever paces this thread, by `name`.
fn spawner(name: &str) -> Worker<Threaded<Infallible>> {
    let waiting = Arc::new(AtomicBool::new(false));
    let channel = spawn(
        Spawn {
            name: name.to_owned(),
            wake: Arc::new(|| {}),
            waiting: Arc::clone(&waiting),
            interrupt: Box::new(|| {}),
        },
        || Ok(Spawner { child: None }),
    )
    .expect("the guest's thread starts");
    Worker::new(channel, waiting)
}
