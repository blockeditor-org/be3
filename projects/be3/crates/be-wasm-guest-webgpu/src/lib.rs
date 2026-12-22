//! A guest that calls the gpu through its generated bindings (be-wasm-gpu-abi) with every shape
//! the WIT uses, both ways, against a real host: be-wasm-host's on V8 and be-wasm-gpu-shim in
//! Chromium. It sends `DONE` once all of it answered as it should, or panics saying what did not.
//!
//! Sent a frame that names one of `NAMES`, it makes that call `REPEATS` times in the step instead,
//! for be-wasm-host's `gpu-calls` example to time.

mod calls;
mod shapes;

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use be_wasm_gpu_abi::tickets;
use be_wasm_guest_abi::{Flow, Guest, Waker};
use calls::Calls;
pub use calls::{NAMES, REPEATS};

pub const DONE: &[u8] = b"done";

/// How many polls a step on a host that can wait gives a run to end in.
const SETTLES: usize = 64;

struct Run<T>(Pin<Box<dyn Future<Output = T>>>);

impl<T> Run<T> {
    fn new(future: impl Future<Output = T> + 'static) -> Self {
        Self(Box::pin(future))
    }

    fn poll(&mut self) -> Option<T> {
        // A step polls again whatever settled, so nothing needs waking.
        let mut context = Context::from_waker(std::task::Waker::noop());
        for _ in 0..SETTLES {
            tickets::settle(true);
            if let Poll::Ready(output) = self.0.as_mut().poll(&mut context) {
                return Some(output);
            }
        }
        None
    }
}

pub struct Probe {
    shapes: Run<()>,
    calls: Option<Calls>,
}

impl Guest for Probe {
    fn start(_waker: Waker, _outbound: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            shapes: Run::new(shapes::run()),
            calls: None,
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _woken: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        if inbound.is_empty() {
            return Ok(match self.shapes.poll() {
                Some(()) => {
                    outbound.push(DONE.to_vec());
                    Flow::Finished
                }
                None => Flow::Running,
            });
        }
        let calls = self.calls.get_or_insert_with(|| {
            Run::new(Calls::new())
                .poll()
                .expect("a device is given at once")
        });
        for name in inbound {
            calls.repeat(str::from_utf8(&name).expect("a call's name is text"));
        }
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Probe);
