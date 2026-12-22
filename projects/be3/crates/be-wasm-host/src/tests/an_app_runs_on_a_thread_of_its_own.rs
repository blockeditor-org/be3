use super::*;

#[test]
fn an_app_runs_on_a_thread_of_its_own() {
    let source = reallocating_guest(
        "(call $host_receive (i32.const 1024))
         (call $host_send (i32.const 2048) (i32.const 4))",
        "(i32.const 2048)",
    );
    let host = host();
    let worker = std::thread::spawn(move || {
        let mut app = host.load_bytes(source.as_bytes()).unwrap();
        app.start().unwrap();
        app.deliver(vec![vec![1, 2, 3, 4]]);
        app.step().unwrap();
        app.take_outbound()
    });
    assert_eq!(worker.join().unwrap(), vec![vec![1, 2, 3, 4]]);
}
