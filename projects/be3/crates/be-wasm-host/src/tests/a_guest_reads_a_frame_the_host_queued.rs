use super::*;

#[test]
fn a_guest_reads_a_frame_the_host_queued() {
    let source = reallocating_guest(
        "(call $host_receive (i32.const 1024))
         (call $host_send (i32.const 2048) (i32.const 4))",
        "(i32.const 2048)",
    );
    let mut app = host().load_bytes(source.as_bytes()).unwrap();
    app.deliver(vec![vec![7, 8, 9, 10]]);
    app.step().unwrap();
    assert_eq!(app.take_outbound(), vec![vec![7, 8, 9, 10]]);
}
