use super::*;

/// A guest's stack may grow to near the end of its thread's real stack, however deep in it the
/// guest is entered: one made near the top of a thread's stack and stepped from far below,
/// past the fixed size V8 would allow below where the thread first entered its isolate, runs.
#[test]
fn a_guest_entered_deep_in_its_threads_stack_runs() {
    let source = guest("(call $host_send (i32.const 2048) (i32.const 4))");
    let host = host();
    let worker = std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || {
            let mut app = host.load_bytes(source.as_bytes()).unwrap();
            app.start().unwrap();
            // Some 4 MiB below where the app was made and started.
            let stepped = deep(64, &mut app);
            (stepped, app.take_outbound())
        })
        .expect("the thread starts");
    let (stepped, sent) = worker.join().expect("the thread ends");
    assert_eq!(stepped, Ok(()), "the guest steps from deep in the stack");
    assert_eq!(sent.len(), 1, "and runs to its end");
}

/// Steps `app` from `depth` frames of 64 KiB further down the stack.
#[inline(never)]
fn deep(depth: usize, app: &mut App) -> Result<(), String> {
    let mut frame = [0u8; 64 << 10];
    std::hint::black_box(&mut frame);
    let stepped = match depth {
        0 => app.step(),
        _ => deep(depth - 1, app),
    };
    std::hint::black_box(&frame);
    stepped
}
