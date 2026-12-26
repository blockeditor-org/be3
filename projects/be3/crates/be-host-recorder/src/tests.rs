use std::sync::Arc;

use be_wasm_host::{App, Host};

use super::*;
use crate::log::{Entry, Given, Reader};

mod a_changed_answer_is_noticed_at_the_step_that_took_it;
mod a_guest_that_calls_every_shape_of_the_gpu_replays_without_one;
mod a_module_marks_its_faults_once_a_run;
mod a_panic_replays_as_it_was_recorded;
mod a_recording_read_within_a_step_replays_up_to_there;
mod an_entry_reads_back_as_it_was_written;
mod an_interrupted_step_replays_into_its_hang;
mod reports_are_read_back_as_they_were_kept;

/// A guest whose `step` is `body`, which may read the clock (`$clock`, into 0), draw 8 random
/// bytes (`$random`, into 8), and send 16 bytes from 0 (`$send`).
fn guest(body: &str) -> Vec<u8> {
    let module = format!(
        r#"(module
            (import "wasi_snapshot_preview1" "clock_time_get"
                (func $clock_time_get (param i32 i64 i32) (result i32)))
            (import "wasi_snapshot_preview1" "random_get"
                (func $random_get (param i32 i32) (result i32)))
            (import "be3:guest/host@0.1.0" "send" (func $host_send (param i32 i32)))
            (import "be3:guest/host@0.1.0" "wake" (func $wake))
            (memory (export "memory") 1 4)
            (func $clock (drop (call $clock_time_get (i32.const 1) (i64.const 1) (i32.const 0))))
            (func $random (drop (call $random_get (i32.const 8) (i32.const 8))))
            (func $send (call $host_send (i32.const 0) (i32.const 16)))
            (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
            (func (export "be3:guest/program@0.1.0#start") (call $clock) (call $send))
            (func (export "be3:guest/program@0.1.0#shutdown") (call $random) (call $send))
            (func (export "be3:guest/program@0.1.0#step") {body})
        )"#
    );
    wat::parse_str(module).expect("the guest is a module")
}

/// `module` on a host with a gpu that draws nothing, heard by `recorder`.
fn recorded(module: &[u8], recorder: &Arc<Recorder>) -> App {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    Host::new(device, queue)
        .expect("the host starts")
        .with_recorder(Some(Arc::clone(recorder) as _))
        .load_bytes(module)
        .expect("the guest loads")
}

/// The recording of the one guest `recorder` heard.
fn recording(recorder: &Recorder) -> Vec<u8> {
    let mut recordings = recorder.recordings();
    assert_eq!(recordings.len(), 1);
    recordings.remove(0).1
}

fn replay(recording: Vec<u8>, module: &[u8]) -> Replay {
    Replay::load(recording, module, |identity| {
        Err(format!("the guest links nothing, and asked for {identity}"))
    })
    .expect("the guest loads again")
}

/// Every step left of `replay`, up to its end.
fn steps(replay: &mut Replay) -> Vec<Step> {
    let mut steps = Vec::new();
    while let Some(step) = replay.step().expect("the guest does as it did") {
        steps.push(step);
    }
    steps
}

/// An empty directory of its own, which goes with it.
struct Directory(std::path::PathBuf);

impl Directory {
    fn new(name: &str) -> Self {
        let directory = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        Self(directory)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
