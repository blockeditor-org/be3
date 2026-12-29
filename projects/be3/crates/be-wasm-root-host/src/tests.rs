use std::{sync::Arc, time::Duration};

use be_lib_layers::{LayerId, LayerList, Surface};
use be_wasm_guest_host::thread::paced;
use be_wasm_host::{Stored, library_file_name};
use be_wasm_root_testing::{
    CHILD_LAYER, CHILD_ORIGIN, HANGS_CHILD, HEARD_LAYER, LOOPS, PAINTER_LAYER, PAINTS, ROOT_LAYER,
    SPINS,
};
use be_wasm_sandbox_host::{Extensions, Holds, Host, Modules};

use super::*;

mod a_child_that_answers_after_its_frame_wakes_the_host;
mod a_frame_answered_in_a_step_that_outlasts_the_patience_is_still_drawn;
mod a_frame_asks_its_host_for_what_the_surface_under_the_pointer_and_the_focus_ask;
mod a_frame_begun_and_polled_is_drawn_without_its_host_ever_waiting;
mod a_frame_past_its_deadline_draws_without_the_child_it_waits_for;
mod a_frame_that_took_in_what_its_child_answered_asks_for_no_other;
mod a_frame_waits_for_its_child_and_shows_it;
mod a_paced_app_awaits_its_pipeline_and_map_on_lavapipe_alike_one_at_a_time_in_parallel_and_over_seeds;
mod a_password_reaches_the_host_only_while_locked_with_none_checked_or_waited_for;
mod a_picture_offered_or_not_wakes_the_host_to_step_its_root;
mod a_picture_the_root_takes_in_late_shows_from_its_next_frame_on;
mod a_root_has_its_host_keep_statistics_only_while_it_watches_them;
mod a_root_names_what_its_child_presented_only_by_handle;
mod a_root_shares_through_its_hosts_share_sheet_where_it_has_one;
mod a_root_that_keeps_waking_itself_without_answering_stops_at_its_patience;
mod a_root_that_never_ends_a_step_is_interrupted;
mod a_root_that_never_rests_holds_up_a_host_going_away_no_longer_than_it_waits;
mod a_root_whose_every_step_outlasts_its_patience_draws_its_frame_late;
mod a_roots_watch_of_program_windows_hears_each_change_once;
mod a_surface_a_child_let_go_of_shows_only_while_the_list_names_it;
mod an_op_the_host_withholds_names_the_root_busy_until_it_is_answered;
mod an_unseen_root_takes_in_what_its_child_answers_with_no_frame_drawn;
mod input_reaches_the_child_under_it_by_the_layers_drawn_last;
mod input_reaches_the_root_with_the_time_it_was_sampled;
mod the_apps_lifecycle_is_queued_once_a_change_and_bounded;
mod the_root_and_its_child_run_in_rounds_with_the_same_trace_one_at_a_time_and_in_parallel;

const ROOT: &[u8] = include_bytes!(env!("ROOT_GUEST_WASM"));

/// The echo guest as a staged app, linked against the base library.
const ECHO_APP: &[u8] = include_bytes!(env!("GUEST_ECHO_APP_WASM"));

const BASE_LIBRARY: &[u8] = include_bytes!(env!("BASE_LIBRARY_WASM"));

const ECHO_ENTRY: &str = be_wasm_root_testing::CHILD_ENTRY;

/// The app the root spawns once told to paint.
const PAINTER_APP: &[u8] = include_bytes!(env!("PAINTER_APP_WASM"));

/// Reads the files the tests' host ships: the echo app, the painter, and the base library, named by
/// its identity, as be-tool-package stages them.
fn shipped(path: &str) -> Result<Stored, String> {
    let bytes = match path {
        ECHO_ENTRY => ECHO_APP,
        be_wasm_painter_testing::ENTRY => PAINTER_APP,
        _ if path == library_file_name(&be_wasm_dylink::identity(BASE_LIBRARY)) => BASE_LIBRARY,
        _ => return Err(format!("no file is shipped as {path}")),
    };
    Ok(Stored::Bytes(bytes.to_vec()))
}

/// What the tests' host gives its root: the modules it ships, on `display`, with what else a root
/// grants the apps and the block stack it spawns. A test's host has no sound output and offers
/// no platform extension.
fn holds(display: be_wasm_host::Display) -> Holds {
    let host = Host {
        shipped: Arc::new(shipped),
        platform: Arc::new(|_, _, _| None),
        recorder: None,
    };
    Holds {
        modules: Modules::Shipped,
        instances: 1 << 12,
        memory: 1 << 44,
        audio: Some(Arc::new(be_wasm_host::capabilities::NoOutput)),
        timers: true,
        display: Some(display),
        extensions: Extensions::All,
        ..Holds::nothing(host)
    }
}

/// The rounds the tests' roots run in (be-sim), their steps all at once: each test's root and its
/// instances run under `sim` but those that test the native frame clock `sim` replaces.
fn rounds() -> Arc<be_sim::Rounds> {
    Arc::new(be_sim::Rounds::scheduled(
        be_sim::Run::Parallel,
        be_sim::Schedule::Canonical,
    ))
}

/// The test root under `sim` (`rounds`).
fn root() -> Root {
    paced(rounds(), root_unpaced)
}

/// The test root, started on this thread, it and its children drawing on a stand-in for the host's
/// device, which takes their work and draws nothing: its children on threads of their own.
fn root_unpaced() -> Root {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let app = be_wasm_host::Host::pure()
        .and_then(|host| {
            host.with_display(device.clone(), queue.clone())
                .load_bytes(ROOT)
        })
        .expect("the root loads");
    Root::start(app, holds(be_wasm_host::Display::ready(device, queue))).expect("the root starts")
}

/// The host's one window the tests' roots draw in: the fixtures' size, a pixel to a point.
fn window() -> be_wasm_root_api::WindowSize {
    be_wasm_root_api::WindowSize {
        width: 400.0,
        height: 240.0,
        pixels_per_point: 1.0,
    }
}

/// Far enough off that a child that answers at all answers before it.
const PATIENT: Duration = Duration::from_secs(60);

/// The guest that awaits its gpu across its steps (be-wasm-guest-paced-gpu).
const PACED_GPU: &[u8] = include_bytes!(env!("PACED_GPU_WASM"));

/// A device on lavapipe, Mesa's software Vulkan, which draws what it is asked to.
fn lavapipe() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("the test has lavapipe");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .expect("lavapipe gives a device")
}

/// The ids of the layers a frame shows, bottom first.
fn shown(done: &FrameDone) -> Vec<LayerId> {
    LayerList::decode(
        done.layers
            .as_deref()
            .expect("the root host fills in the layers"),
    )
    .expect("the frame is a layer list")
    .windows
    .iter()
    .flat_map(|window| window.layers.iter().map(|layer| layer.id))
    .collect()
}

/// What asks for a frame for the frame clock's `time`.
fn request(time: u64) -> FrameRequest {
    FrameRequest {
        time,
        wall_clock: 0,
        utc_offset: 0,
        preferences: Default::default(),
        windows: vec![be_wasm_root_api::ShownWindow {
            window: None,
            size: window(),
            safe_area: Default::default(),
        }],
        reports: Vec::new(),
        held: None,
        presents_late: false,
        clock_stopped: false,
        host_popups: Vec::new(),
        displays: Vec::new(),
    }
}

/// Draws a frame of the root for the frame clock's `time`.
fn step(root: &mut Root, time: u64) -> FrameDone {
    root.frame(request(time), Instant::now() + PATIENT)
        .expect("the root draws")
}

/// The layer `id` of a frame's one window, if it shows.
fn layer_of(done: &FrameDone, id: LayerId) -> Option<be_lib_layers::Layer> {
    LayerList::decode(
        done.layers
            .as_deref()
            .expect("the root host fills in the layers"),
    )
    .expect("the frame is a layer list")
    .windows
    .into_iter()
    .flat_map(|window| window.layers)
    .find(|layer| layer.id == id && layer.shown)
}

/// Hands the root the key `key` pressed and let go, with `modifiers` held around it.
fn press_key(root: &mut Root, key: be_lib_ui_types::Key, modifiers: be_lib_ui_types::Modifiers) {
    use be_lib_ui_types::input::{Input, Keystroke, encode};
    let stroke = |pressed| {
        Input::Key(Keystroke {
            key: Some(key),
            pressed,
            ..Keystroke::default()
        })
        .into()
    };
    let events = [
        Input::Modifiers(modifiers).into(),
        stroke(true),
        stroke(false),
        Input::Modifiers(be_lib_ui_types::Modifiers::NONE).into(),
    ];
    root.input(None, 1.0, encode(&events))
        .expect("the root takes input");
}
