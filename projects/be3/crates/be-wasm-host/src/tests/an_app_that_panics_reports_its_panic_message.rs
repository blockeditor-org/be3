use super::*;

#[test]
fn an_app_that_panics_reports_its_panic_message() {
    let message = "the count overflowed\n(at src/counter.rs:12:9)";
    let source = format!(
        r#"(module
            (import "env" "memory" (memory 1 4))
            (import "be3:guest/host@0.1.0" "panic" (func $host_panic (param i32 i32)))
            (data (i32.const 64) "{text}")
            (func (export "be3:guest/program@0.1.0#start"))
            (func (export "be3:guest/program@0.1.0#shutdown"))
            (func (export "be3:guest/program@0.1.0#step")
                (call $host_panic (i32.const 64) (i32.const {length}))
                unreachable)
        )"#,
        text = escaped(message.as_bytes()),
        length = message.len(),
    );
    let mut app = host().load_bytes(source.as_bytes()).unwrap();
    app.start().unwrap();

    let failure = app.step().expect_err("a panicking app fails its step");

    assert_eq!(failure, message);
    assert_eq!(app.step(), Ok(()), "an app that panicked is not run again");
}
