use super::*;

#[test]
fn an_app_runs_its_constructors_before_it_starts() {
    let source = r#"(module
        (import "env" "memory" (memory 1 4))
        (import "be3:guest/host@0.1.0" "send" (func $host_send (param i32 i32)))
        (func (export "__wasm_call_ctors")
            (i32.store8 (i32.const 16) (i32.const 1)))
        (func (export "be3:guest/program@0.1.0#start")
            (call $host_send (i32.const 16) (i32.const 1)))
        (func (export "be3:guest/program@0.1.0#shutdown"))
        (func (export "be3:guest/program@0.1.0#step"))
    )"#;
    let mut app = host().load_bytes(source.as_bytes()).unwrap();

    app.start().unwrap();

    assert_eq!(app.take_outbound(), vec![vec![1]]);
}
