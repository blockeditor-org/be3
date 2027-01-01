use std::{
    collections::BTreeMap,
    io::Read as _,
    path::Path,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

use be_host_root::keeper::Keeper;
use be_wasm_host::{App, Host};

use super::*;
use crate::log::{Entry, Given, Reader};
use crate::logs::{Ours, Tidied, found, larges, tidy};
use crate::recorder::nanos;
use crate::tests::a_copy_of_a_guests_memory_takes_the_place_of_what_came_before::COUNTS;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;
use be_host_root::keeper::WindowFrame;
use be_lib_geometry::{Pos2, Rect, pos2, vec2};
use be_lib_layers::{Affine, LayerId, Surface};
use be_lib_ui_types::effect::EffectSlab;
use std::collections::BTreeSet;
use std::fs::File;
use std::time::SystemTime;

mod a_changed_answer_is_noticed_at_the_step_that_took_it;
mod a_copy_of_a_guests_memory_takes_the_place_of_what_came_before;
mod a_file_cut_short_is_read_up_to_its_last_whole_frame;
mod a_guest_given_a_secret_is_never_copied;
mod a_guest_that_calls_every_shape_of_the_gpu_replays_without_one;
mod a_guest_that_sends_nothing_stops_no_other;
mod a_guest_whose_files_made_room_is_in_no_later_report;
mod a_guest_whose_memory_may_move_records_on_from_a_copy_made_as_it_rests;
mod a_large_frame_counts_toward_what_its_guest_may_hold;
mod a_large_frame_is_written_once_for_all_it_is_given_to;
mod a_large_frame_the_disk_refuses_is_named_by_no_report;
mod a_large_frame_two_guests_name_goes_with_the_last_of_them;
mod a_module_built_again_replays_while_it_calls_its_host_alike;
mod a_module_marks_its_faults_once_a_run;
mod a_panic_replays_as_it_was_recorded;
mod a_recording_read_within_a_step_replays_up_to_there;
mod a_report_begins_with_the_last_copy_made_long_enough_before_its_mark;
mod a_report_deleted_goes_once_it_is_forgotten_or_at_the_next_start;
mod a_run_its_system_closes_ended_by_no_fault;
mod a_run_that_ended_is_replayed_from_past_what_went;
mod a_secret_sent_once_recording_is_off_takes_what_reports_hold_of_its_guest;
mod a_zip_leaves_out_only_the_recordings_that_do_not_fit;
mod an_entry_reads_back_as_it_was_written;
mod an_interrupted_step_replays_into_its_hang;
mod another_asked_aside_leaves_the_replay_as_it_was;
mod guests_that_run_hold_no_more_than_all_may;
mod past_what_all_may_hold_the_recordings_that_ended_first_go;
mod reports_are_read_back_as_they_were_kept;
mod the_app_in_front_at_each_mark_is_kept_before_the_rest_of_any_report;
mod the_apps_in_a_reports_picture_are_pictured_apart_until_one_is_given_a_secret;
mod turned_off_it_keeps_what_reports_name_and_records_no_more;
mod what_a_guest_given_a_secret_said_as_it_stopped_is_left_out;
mod what_a_run_left_waits_for_its_report;
mod what_a_window_showed_reads_back_frame_by_frame;
mod what_a_window_showed_reads_back_from_a_copy_on;
mod what_came_before_the_first_copy_a_recording_needs_goes;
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
                long: 32 << 20,
                before: Duration::ZERO,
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

/// The name of each guest of the last run of the host whose data directory is `data` and what is
/// kept of it, in the order they were loaded.
fn recordings(data: &Path) -> Vec<(String, Vec<u8>)> {
    let directory = data.join("reports/logs");
    let found = logs::found(&directory);
    let run = found.last().map(|file| file.name.run);
    let read = |name: String| {
        let bytes = std::fs::read(directory.join(&name)).unwrap_or_default();
        (name, bytes)
    };
    let larges = logs::larges(&directory).into_iter();
    let larges = larges.filter(|(of, ..)| Some(*of) == run);
    let larges: Vec<_> = larges.map(|(_, large, _)| read(large)).collect();
    let mut guests = BTreeMap::<usize, Vec<(String, Vec<u8>)>>::new();
    for file in found.iter().filter(|file| Some(file.name.run) == run) {
        let files = guests
            .entry(file.name.guest)
            .or_insert_with(|| larges.clone());
        files.push(read(file.name.file()));
    }
    let whole = guests
        .into_values()
        .map(|files| logs::unpack(files).recording);
    whole
        .filter_map(|whole| Some((Header::read(&whole).ok()?.name, whole)))
        .collect()
}

/// What is saved of `reports`.
fn zip(run: &Run, reports: Vec<u64>) -> be_host_root::keeper::Zip {
    let (zips, zipped) = mpsc::channel();
    let answer = Box::new(move |zip| {
        let _ = zips.send(zip);
    });
    run.reports.zip(reports, answer);
    zipped.recv().expect("it answers").expect("it zips")
}

/// What `report` names of each guest, in the order they were loaded.
fn named(run: &Run, report: u64) -> Vec<Recorded> {
    let mut archive = Archive::open(zip(run, vec![report]).bytes).expect("it is a zip");
    let mut reports = archive.reports().expect("it holds reports");
    let about = reports.remove(0).about.expect("this build wrote it");
    about.recordings
}

/// A frame with no head that no compression makes smaller, of its own by `seed`.
fn noise(seed: u64, bytes: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64 ^ seed;
    let words = std::iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()
    });
    [0].into_iter()
        .chain(words.take(bytes / 8).flatten())
        .collect()
}

/// `module` on a host with a gpu that draws nothing, heard by `run`.
fn recorded(module: &[u8], run: &Run) -> App {
    recorded_at(Vec::new(), module, run)
}

/// The same, at `path` from the root.
fn recorded_at(path: Vec<u64>, module: &[u8], run: &Run) -> App {
    let by = run.recorder();
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    Host::new(device, queue)
        .expect("the host starts")
        .with_recorder(Some(be_wasm_host::tape::Heard { by, path }))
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

/// Steps `app` until every file of `run` goes on from a copy of a guest's memory, with so long
/// between two steps, and answers how many it took.
fn steps_until_copied(run: &Run, app: &mut App, apart: Duration) -> usize {
    let logs = run.data.0.join("reports/logs");
    let copied = || {
        let files = found(&logs);
        !files.is_empty() && files.iter().all(|file| file.name.part > 0)
    };
    let patience = Instant::now() + Duration::from_secs(60);
    let (mut ran, mut stepped) = (0, Instant::now());
    while !copied() {
        assert!(Instant::now() < patience, "it was never copied");
        if stepped.elapsed() < apart {
            std::thread::yield_now();
            continue;
        }
        app.step().unwrap();
        (stepped, ran) = (Instant::now(), ran + 1);
    }
    ran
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

/// The names of the files `zip` holds that are of `logs`.
fn logs_in(zip: Vec<u8>) -> Vec<String> {
    let mut read = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("it is a zip");
    let mut held = Vec::new();
    let mut packed = read.by_name("recordings.zst").expect("it holds them");
    packed.read_to_end(&mut held).expect("it is read");
    let files = logs::packed(&held).expect("they are packed");
    files.into_keys().collect()
}

/// A directory of `files`, each with how many MB it has and how long after the first it was
/// written last.
fn holding(name: &str, files: &[(&str, u64, u64)]) -> Directory {
    let directory = Directory::new(name);
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    for (name, megabytes, after) in files {
        let file = File::create(directory.0.join(name)).expect("a file");
        file.set_len(megabytes << 20).expect("it holds nothing yet");
        let at = start + Duration::from_secs(*after);
        file.set_modified(at).expect("it has a time");
    }
    directory
}
fn left(directory: &Directory) -> Vec<String> {
    let files = found(&directory.0).into_iter().map(|file| file.name.file());
    let larges = larges(&directory.0).into_iter().map(|(_, file, _)| file);
    let mut left: Vec<_> = files.chain(larges).collect();
    left.sort_unstable();
    left
}
fn names<const N: usize>(names: [&str; N]) -> BTreeSet<String> {
    names.map(str::to_owned).into()
}
fn ours(runs: bool, larges: &[&str]) -> Ours {
    Ours {
        runs,
        first: 0,
        larges: larges.iter().map(|large| (*large).to_owned()).collect(),
    }
}

fn placed(id: u64, left: f32, present: Option<u64>) -> Placed {
    Placed {
        id: LayerId(id),
        surface: match present {
            Some(_) => Surface::Screen {
                instance: 1 << 63,
                surface: 3,
            },
            None => Surface::Fill,
        },
        present,
        size: (300, 200),
        transform: Affine::from_axes(vec2(0.5, 0.0), vec2(0.0, 0.5), pos2(left, 20.0)),
        clip: Rect::from_min_max(Pos2::ZERO, pos2(300.0, 200.0)),
        corner_radii: [4.0, 4.0, 0.0, 0.0],
        opacity: 1.0,
        fill: present.is_none().then_some([1, 2, 3, 255]),
        effect: present.is_none().then(|| EffectSlab {
            effect: "glass".to_owned(),
            panes: Vec::new(),
        }),
        held: false,
    }
}
fn window(window: Option<u64>, layers: Vec<Placed>) -> WindowFrame {
    WindowFrame {
        window,
        size: [400.0, 300.0],
        pixels_per_point: 2.0,
        background: [9, 8, 7, 255],
        layers,
    }
}
/// What `frame` was made of.
fn made(frame: &Frame) -> WindowFrame {
    WindowFrame {
        window: frame.window,
        size: frame.size,
        pixels_per_point: frame.pixels_per_point,
        background: frame.background,
        layers: frame
            .layers
            .iter()
            .map(|layer| Placed::clone(layer))
            .collect(),
    }
}
