use super::*;

#[test]
fn a_pure_guest_may_not_have_two_memories() {
    let refused = Host::pure()
        .unwrap()
        .load_bytes(
            br#"(module
                (memory 1) (memory 1)
                (func (export "be3:guest/program@0.1.0#start")) (func (export "be3:guest/program@0.1.0#step")) (func (export "be3:guest/program@0.1.0#shutdown")))"#,
        )
        .err()
        .expect("a guest with two memories is refused");
    assert!(refused.contains("may not"), "{refused}");
}
