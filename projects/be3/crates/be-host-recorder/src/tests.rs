use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use be_host_root::keeper::Keeper;
use be_wasm_host::{App, Host};

use super::*;
use crate::log::{Entry, Given, Reader};

mod a_changed_answer_is_noticed_at_the_step_that_took_it;
mod a_copy_of_a_guests_memory_takes_the_place_of_what_came_before;
mod a_file_cut_short_is_read_up_to_its_last_whole_frame;
mod a_guest_that_calls_every_shape_of_the_gpu_replays_without_one;
mod a_large_frame_is_written_once_for_all_it_is_given_to;
mod a_module_built_again_replays_while_it_calls_its_host_alike;
mod a_module_marks_its_faults_once_a_run;
mod a_panic_replays_as_it_was_recorded;
mod a_recording_read_within_a_step_replays_up_to_there;
mod a_run_its_system_closes_ended_by_no_fault;
mod a_secret_sent_once_recording_is_off_takes_what_reports_hold_of_its_guest;
mod a_zip_too_large_leaves_the_oldest_recordings_out;
mod an_entry_reads_back_as_it_was_written;
mod an_interrupted_step_replays_into_its_hang;
mod past_what_all_may_hold_the_recordings_that_ended_first_go;
mod reports_are_read_back_as_they_were_kept;
mod turned_off_it_keeps_what_reports_name_and_records_no_more;
mod what_a_guest_given_a_secret_said_as_it_stopped_is_left_out;
mod what_came_since_a_guest_last_sent_anything_goes_as_it_says_a_secret_may_follow;

/// A guest whose `step` is `body`, which may read the clock (`$clock`), draw 8 random bytes
/// (`$random`), and send both as a frame with no head (`$send`).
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
            (func $clock (drop (call $clock_time_get (i32.const 1) (i64.const 1) (i32.const 8))))
            (func $random (drop (call $random_get (i32.const 16) (i32.const 8))))
            (func $send (call $host_send (i32.const 7) (i32.const 17)))
            (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) (i32.const 1024))
            (func (export "be3:guest/program@0.1.0#start") (call $clock) (call $send))
            (func (export "be3:guest/program@0.1.0#shutdown") (call $random) (call $send))
            (func (export "be3:guest/program@0.1.0#step") {body})
        )"#
    );
    wat::parse_str(module).expect("the guest is a module")
}

/// A run that records, in a directory of its own.
struct Run {
    data: Directory,
    reports: Arc<dyn Keeper>,
}

impl Run {
    fn new(name: &str) -> Self {
        Self::within(
            name,
            Limits {
                due: u64::MAX,
                rests: Duration::ZERO,
                must: u64::MAX,
                long: u64::MAX,
            },
        )
    }

    fn within(name: &str, limits: Limits) -> Self {
        let data = Directory::new(name);
        std::fs::create_dir_all(data.0.join("reports")).expect("a directory");
        std::fs::write(data.0.join("reports/recording"), b"").expect("the switch is on");
        Self {
            reports: Reports::within(&data.0, limits),
            data,
        }
    }

    fn recorder(&self) -> Arc<dyn be_wasm_host::tape::Recorder> {
        self.reports.recorder().expect("it records")
    }

    /// The recording of each guest so far.
    fn recordings(&self) -> Vec<(String, Vec<u8>)> {
        self.reports.finish();
        recordings(&self.data.0)
    }

    /// The recording of the one guest it heard.
    fn recording(&self) -> Vec<u8> {
        let mut recordings = self.recordings();
        assert_eq!(recordings.len(), 1);
        recordings.remove(0).1
    }
}

/// `module` on a host with a gpu that draws nothing, heard by `run`.
fn recorded(module: &[u8], run: &Run) -> App {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    Host::new(device, queue)
        .expect("the host starts")
        .with_recorder(Some(run.recorder().into()))
        .load_bytes(module)
        .expect("the guest loads")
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
