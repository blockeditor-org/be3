use super::*;

#[test]
fn a_guest_pointer_past_its_memory_is_refused() {
    let source = guest("(drop (call $ask_adapter (i32.const 2000000000) (global.get $length)))");
    let mut app = host().load_bytes(source.as_bytes()).unwrap();
    let error = app.step().expect_err("the pointer should be refused");
    assert!(error.contains("run past the guest's memory"), "{error}");
}
