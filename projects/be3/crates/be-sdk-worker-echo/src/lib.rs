//! The smallest worker (be_sdk_worker::Work, exported by worker.rs), which be-wasm-sandbox-host's
//! and be-wasm-root-web-testing's tests call as the echo app's: it answers each job with `ECHOED`
//! followed by it, except `STOP`, which stops it.

use be_sdk_worker::{Work, Worker};

pub const ECHO: Worker<Vec<u8>, Vec<u8>> = Worker::new("echo-worker.wasm");

/// What the worker puts before each job it answers.
pub const ECHOED: &[u8] = b"echoed ";

/// The job that stops the worker, which panics with `STOPPED`.
pub const STOP: &[u8] = b"stop";

/// Why the worker stopped when it was sent `STOP`.
pub const STOPPED: &str = "the echo worker was asked to stop";

#[derive(Default)]
pub struct Echo;

impl Work for Echo {
    type Job = Vec<u8>;
    type Answer = Vec<u8>;

    fn run(&mut self, job: Vec<u8>) -> Vec<u8> {
        assert!(job != STOP, "{STOPPED}");
        [ECHOED, &job].concat()
    }
}
