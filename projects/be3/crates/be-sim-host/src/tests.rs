use super::*;

mod a_device_whose_clock_runs_ahead_of_its_server_says_so_over_its_files;
mod a_drawn_be_host_shows_the_same_pixels_one_at_a_time_and_in_parallel;
mod a_root_run_without_a_ui_registers_the_distributors_endpoint_again_once_its_stack_connects;
mod a_text_is_made_however_the_calls_between_the_apps_are_held_back;
mod be_hosts_root_path_adds_an_account_by_target_alike_one_at_a_time_and_in_parallel;
mod be_hosts_root_path_copies_and_pastes_through_the_windows_clipboard_alike_one_at_a_time_and_in_parallel;
mod be_hosts_root_path_declares_a_silently_dropped_connection_lost_on_its_clock_alike_one_at_a_time_and_in_parallel;
mod be_hosts_root_path_goes_offline_and_back_through_drive_alike_one_at_a_time_and_in_parallel;
mod be_hosts_root_path_holds_calls_by_seed_by_setup_and_through_drive;
mod be_hosts_root_path_moves_its_clock_only_by_drives_pause_alike_one_at_a_time_and_in_parallel;
mod be_hosts_root_path_takes_drives_holds_within_frame_and_counts_frames_as_it_did;
mod be_root_in_be_hosts_root_path_reaches_its_account_picker_the_same_every_run;
mod be_root_run_without_a_ui_answers_the_platforms_push_asks_through_its_instance;
mod every_interface_the_test_host_relays_is_named_by_its_methods;
mod the_network_reaches_the_server_alike_one_at_a_time_and_in_parallel;
mod the_root_the_stack_a_type_module_and_an_app_give_the_same_trace_one_at_a_time_and_in_parallel;
mod two_be_hosts_in_process_stepped_in_turn_keep_their_notices_apart;

/// Waits until the workspace be-root opened as it started (`in_host_signed_in`) shows its files
/// and its stack is in step.
fn opened(running: &mut InHost) {
    running.host.drive(&["wait", "Pane \"Files\""]);
    running.host.drive(&["synced"]);
}

/// be-host's root path in process on the seams (`be_host::testing`): the host first, which its
/// root's instances are stepped by, then the seams they step on.
struct InHost {
    host: be_host::testing::InProcess,
    seams: Seams,
    /// The account signed in on the test's server, when it started signed in.
    account: Option<uuid::Uuid>,
}

/// Starts be-host with be-root, on seams whose rounds run as `run` says,
/// in a fresh data directory, its window `WINDOW`'s size.
fn in_host(run: Run) -> InHost {
    in_host_signed_in(run, false)
}

/// Starts be-host as `in_host` does; if `signed_in`, its root spawns the block stack's instance
/// with a dev workspace of an account on the test's server, signed in with its token, as
/// `--dev-workspace` has it.
fn in_host_signed_in(run: Run, signed_in: bool) -> InHost {
    in_host_with(
        Setup {
            run,
            ..Setup::default()
        },
        signed_in,
    )
}

/// Starts be-host as `in_host_signed_in` does, on seams `setup` makes.
fn in_host_with(setup: Setup, signed_in: bool) -> InHost {
    in_host_as(setup, signed_in, None)
}

/// Starts be-host as `in_host_with` does, its root run without a UI and handed `asks`
/// (`be_host::testing::background`) when there are some.
fn in_host_as(
    setup: Setup,
    signed_in: bool,
    background: Option<Vec<be_wasm_root_api::PushAskKind>>,
) -> InHost {
    in_host_at(setup, signed_in, background, WALL, false)
}

/// Starts be-host as `in_host_as` does, its own wall clock reading `wall` as it starts where the
/// server's reads `WALL`, and its window drawn on lavapipe when `gpu`.
fn in_host_at(
    setup: Setup,
    signed_in: bool,
    background: Option<Vec<be_wasm_root_api::PushAskKind>>,
    wall: Duration,
    gpu: bool,
) -> InHost {
    let seams = Seams::new(&setup).expect("the seams are made");
    let account = signed_in.then(|| seams.server().account("Dev").id);
    let arguments = account.map(|account| {
        let server = seams.server();
        be_host_root::Arguments {
            given: vec![format!("--dev-workspace={}", server.url())],
            secret: Some(server.token(account)),
        }
    });
    let seams_of = be_host::testing::Seams {
        keeper: None,
        over: None,
        app: be_host_root::BE_ROOT.to_owned(),
        data_dir: seams.directory().join("host"),
        net: seams.net().clone(),
        pacer: seams.pacer(),
        advance: Box::new(seams.advance()),
        wall,
        window: be_host::testing::WindowSize {
            size: beui::vec2(WINDOW.width, WINDOW.height),
            scale: 1.0,
        },
        safe_area: Default::default(),
        screen: None,
        share_sheet: false,
        recorded: None,
        touched: false,
        epaper: false,
        gpu,
        arguments: arguments.unwrap_or_default(),
    };
    let host = match background {
        Some(asks) => be_host::testing::background(seams_of, asks),
        None => be_host::testing::root(seams_of),
    }
    .expect("be-host starts");
    InHost {
        host,
        seams,
        account,
    }
}
