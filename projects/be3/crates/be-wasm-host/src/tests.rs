use super::*;

fn host() -> Host {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    Host::new(device, queue).unwrap()
}

fn escaped(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("\\{byte:02x}")).collect()
}

/// A guest whose `$ask_adapter` asks for an adapter of the feature level named by the string at a
/// pointer, `$level`'s at 0: a gpu call that reads the guest's memory, answering a ticket.
fn guest(body: &str) -> String {
    reallocating_guest(body, "unreachable")
}

/// A guest whose `cabi_realloc` is `realloc`, which `$poll` calls: it answers a list.
fn reallocating_guest(body: &str, realloc: &str) -> String {
    format!(
        r#"(module
            (import "env" "memory" (memory 1 4))
            (import "{webgpu}" "get-gpu" (func $get_gpu (result i32)))
            (import "{tickets}" "request-adapter" (func $request_adapter
                (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32) (result i32)))
            (import "{tickets}" "poll" (func $poll (param i32 i32 i32 i32)))
            (import "be3:guest/host@0.1.0" "send" (func $host_send (param i32 i32)))
            (import "be3:guest/host@0.1.0" "receive" (func $host_receive (param i32)))
            (data (i32.const 0) "{LEVEL}")
            (global $length i32 (i32.const {length}))
            (func $ask_adapter (param $at i32) (param $length i32) (result i32)
                (call $request_adapter (call $get_gpu) (i32.const 1)
                    (i32.const 1) (local.get $at) (local.get $length)
                    (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0)))
            (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) {realloc})
            (func (export "be3:guest/program@0.1.0#start"))
            (func (export "be3:guest/program@0.1.0#shutdown"))
            (func (export "be3:guest/program@0.1.0#step") {body})
        )"#,
        length = LEVEL.len(),
        webgpu = be_wasm_gpu_host::canonical::webgpu::MODULE,
        tickets = be_wasm_gpu_host::canonical::tickets::MODULE,
    )
}

const LEVEL: &str = "core";

/// A root library: the memory it imports, its table and stack pointer, and what the app above
/// it reaches through it.
fn root() -> &'static str {
    r#"(module
        (import "env" "memory" (memory 2 4))
        (import "be3:guest/host@0.1.0" "send" (func $host_send (param i32 i32)))
        (table (export "__indirect_function_table") 2 funcref)
        (elem (i32.const 1) $double)
        (global $stack (export "__stack_pointer") (mut i32) (i32.const 4096))
        (global (export "counter") i32 (i32.const 2048))
        (func $double (export "double") (param i32) (result i32)
            (i32.mul (local.get 0) (i32.const 2)))
        (func (export "send") (param i32 i32) (call $host_send (local.get 0) (local.get 1)))
    )"#
}

/// An app linked against `root()`, which calls a function of the root's through its table, counts
/// in the root's data and reads its own relocated data, and sends 42 + 5 when every one held.
fn linked_app() -> Vec<u8> {
    let (app, root) = unplanned_app();
    be_wasm_dylink::planned(&app, &[root]).unwrap()
}

/// `linked_app()` before its plan is made, and the library it names.
fn unplanned_app() -> (Vec<u8>, Vec<u8>) {
    let root = wat::parse_str(root()).unwrap();
    (unplanned_app_on(&root), root)
}

/// An app that is linked against `root`, a library that defines what `root()` does.
fn unplanned_app_on(root: &[u8]) -> Vec<u8> {
    let app = r#"(module
        (import "env" "memory" (memory 1 4))
        (import "env" "__indirect_function_table" (table 0 funcref))
        (import "env" "__stack_pointer" (global $stack (mut i32)))
        (import "env" "__memory_base" (global $memory_base i32))
        (import "env" "__table_base" (global $table_base i32))
        (import "env" "send" (func $send (param i32 i32)))
        (import "GOT.mem" "counter" (global $counter (mut i32)))
        (import "GOT.mem" "own_value" (global $own_value (mut i32)))
        (import "GOT.func" "double" (global $double (mut i32)))
        (type $doubling (func (param i32) (result i32)))
        (global (export "own_value") i32 (i32.const 64))
        (global (export "__be3_lib_0_{IDENTITY}") i32 (i32.const 0))
        (global (export "__be3_dylink_256_2_1_0") i32 (i32.const 0))
        (func (export "__wasm_apply_data_relocs")
            (i32.store offset=64 (global.get $memory_base) (i32.const 5)))
        (func (export "be3:guest/program@0.1.0#start")
            (i32.store (global.get $counter) (i32.add (i32.load (global.get $counter)) (i32.const 1)))
            (if (i32.ne (i32.load (i32.const 2048)) (i32.const 1)) (then unreachable)))
        (func (export "be3:guest/program@0.1.0#shutdown"))
        (func (export "be3:guest/program@0.1.0#step")
            (i32.store8 offset=200 (global.get $memory_base)
                (i32.add
                    (call_indirect (type $doubling) (i32.const 21) (global.get $double))
                    (i32.load (global.get $own_value))))
            (call $send (i32.add (global.get $memory_base) (i32.const 200)) (i32.const 1)))
    )"#
    .replace("{IDENTITY}", &be_wasm_dylink::identity(root));
    wat::parse_str(app).unwrap()
}

const ECHO: &[u8] = include_bytes!(env!("GUEST_ECHO_WASM"));

const WEBGPU: &[u8] = include_bytes!(env!("GUEST_WEBGPU_WASM"));

const COUNTER_TYPES: &[u8] = include_bytes!(env!("COUNTER_TYPES_WASM"));

/// Every frame the counter's type module sends from its start until it has described its type's
/// blank content, which it describes, run on a host seeded with `seed`.
fn counter_answers(seed: [u8; 32]) -> Vec<Vec<u8>> {
    use be_sdk_type_api::ops::Connection;
    use be_sdk_type_api::ops::Incoming;
    use be_sdk_type_api::ops::Side;
    use be_sdk_type_api::replicas::embed as replicas;
    let waiting = std::sync::Arc::default();
    let channel = Host::pure()
        .unwrap()
        .with_seed(seed)
        .spawn(
            "be3.counter".to_owned(),
            |host| host.load_bytes(COUNTER_TYPES),
            std::sync::Arc::new(|| {}),
            std::sync::Arc::clone(&waiting),
        )
        .unwrap();
    let mut worker = be_wasm_guest_host::Worker::new(channel, waiting);
    let deadline = be_wasm_guest_host::Deadline::after(std::time::Duration::from_secs(60));
    let mut host = Connection::new(Side::Host);
    let started = replicas::start(&mut host);
    assert_eq!(worker.queue(host.take_outbound()), None);
    let (mut sent, mut described) = (Vec::new(), None);
    loop {
        for frame in worker.take_received() {
            host.receive(&frame).unwrap();
            sent.push(frame);
        }
        while let Some(event) = host.next_event() {
            match event {
                Incoming::Completed { op, outcome } if op == started.op() => {
                    let types = started.decode(outcome).expect("the module lists its types");
                    let info = types.first().expect("it has a type");
                    described = Some(replicas::describe(
                        &mut host,
                        info.content_type,
                        info.blank.clone(),
                        uuid::Uuid::nil(),
                    ));
                    assert_eq!(worker.queue(host.take_outbound()), None);
                }
                Incoming::Completed { op, outcome }
                    if described.is_some_and(|described| described.op() == op) =>
                {
                    let answered = described.unwrap().decode(outcome);
                    assert!(matches!(answered, Ok(Ok(_))), "{answered:?}");
                    return sent;
                }
                _ => {}
            }
        }
        assert!(
            worker.wait(deadline).expect("the module runs"),
            "the module never answered"
        );
    }
}

fn echo_frames(
    worker: &mut be_wasm_guest_host::Worker<
        be_wasm_guest_host::thread::Threaded<std::convert::Infallible>,
    >,
    wanted: &[&[u8]],
) -> Result<Vec<Vec<u8>>, String> {
    let mut received = Vec::new();
    while !wanted
        .iter()
        .all(|frame| received.iter().any(|got: &Vec<u8>| got == frame))
    {
        let deadline = be_wasm_guest_host::Deadline::after(std::time::Duration::from_secs(60));
        if !worker.wait(deadline)? {
            return Err(format!("the guest sent only {received:?}"));
        }
        received.extend(worker.take_received());
    }
    Ok(received)
}

mod a_code_cache_entry_that_is_not_whole_or_not_the_modules_is_refused;
mod a_code_cache_entry_v8_refuses_costs_only_the_compile;
mod a_compile_waits_only_for_one_of_the_same_bytes;
mod a_display_beside_another_shares_its_pipelines;
mod a_guest_asks_for_an_adapter_and_reports_its_ticket;
mod a_guest_drives_wasi_webgpu_through_its_generated_bindings;
mod a_guest_entered_deep_in_its_threads_stack_runs;
mod a_guest_pointer_past_its_memory_is_refused;
mod a_guest_reads_a_frame_the_host_queued;
mod a_guest_that_breaks_the_abi_is_stopped_with_why;
mod a_guest_that_declares_garbage_collected_types_is_refused;
mod a_guest_that_grows_its_memory_is_read_where_it_grew;
mod a_guest_that_never_reaches_the_gpu_opens_no_device;
mod a_guest_that_reaches_the_gpu_without_a_device_is_told_why;
mod a_guest_that_reads_past_its_memory_traps;
mod a_guest_that_stops_in_a_host_call_reaches_no_other;
mod a_guest_that_would_have_threads_is_refused;
mod a_guests_wait_on_a_held_clock_returns_once_the_clock_is_held_past_it;
mod a_library_is_compiled_as_it_was_read_with_only_the_exports_asked_for;
mod a_library_is_hashed_once_and_known_by_its_checksum_from_then_on;
mod a_library_that_is_not_what_it_is_named_is_refused;
mod a_memory_a_module_defines_grows_no_further_than_its_hosts_limit;
mod a_module_compiled_ahead_is_read_once_and_loaded_once;
mod a_module_from_bytes_compiles_once_and_each_instance_runs_on_its_own;
mod a_module_from_bytes_imports_the_memory_it_defines;
mod a_module_from_bytes_is_capped_at_the_memory_each_instance_is_given;
mod a_module_is_kept_and_shared_for_as_long_as_an_app_runs_on_it;
mod a_module_that_is_no_pure_guests_runs_as_none;
mod a_new_build_takes_the_code_of_unchanged_modules_and_removes_the_rest;
mod a_pure_guest_echoes_and_wakes_on_a_thread_of_its_own;
mod a_pure_guest_may_not_have_two_memories;
mod a_pure_guest_may_not_import_more_of_wasi_than_it_is_answered;
mod a_pure_guest_may_not_outgrow_its_memory_limit;
mod a_pure_guest_that_hangs_is_interrupted;
mod a_pure_guest_that_panics_reports_its_panic_message;
mod a_pure_guests_hash_keys_come_from_its_seed;
mod a_pure_guests_randomness_is_chacha20s_stream_from_its_seed;
mod a_run_after_a_panicked_test_prints_no_summary_of_its_own;
mod a_standalone_app_with_a_memory_of_its_own_paints_through_the_gpu;
mod a_test_run_that_panicked_goes_on_after_the_test_it_was_in;
mod a_trap_in_a_library_names_its_functions;
mod a_trap_names_functions_whose_names_are_kept_compressed;
mod a_trap_shows_its_functions_numbers_where_their_names_do_not_read;
mod a_type_module_answers_on_a_thread_of_its_own;
mod a_type_module_built_for_wasip1_imports_a_pure_guests_wasi_and_answers_alike_from_one_seed;
mod a_wasi_call_naming_more_than_the_memory_is_refused;
mod an_app_in_a_tests_rounds_reads_no_real_time_or_randomness;
mod an_app_linked_against_a_library_runs_on_it;
mod an_app_runs_its_constructors_before_it_starts;
mod an_app_runs_on_a_thread_of_its_own;
mod an_app_runs_on_when_another_is_interrupted;
mod an_app_that_names_libraries_without_a_plan_is_refused;
mod an_app_that_panics_reports_its_panic_message;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod an_entry_a_start_died_with_is_not_handed_to_the_driver_again;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod an_entry_the_driver_does_not_take_is_replaced;
mod an_instance_given_files_or_the_network_is_recorded_no_further;
mod an_interrupted_app_stops_while_it_runs;
mod an_interrupted_host_loads_no_app;
mod each_app_numbers_its_generations_apart;
mod every_wasi_call_a_pure_guest_is_answered_is_defined;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod kept_on_lavapipe;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod pipelines_past_the_most_that_is_kept_leave_the_last_that_fit;
mod the_pipelines_a_driver_compiled_are_kept_for_the_next_start;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod the_words_an_app_relocates_are_listed_as_data;
mod what_malloc_holds_of_freed_memory_is_given_back;
