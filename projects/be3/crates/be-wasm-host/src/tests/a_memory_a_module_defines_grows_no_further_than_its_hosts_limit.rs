use super::*;

/// Sends how many pages its memory had as it asked for 16 more, 255 for refused.
const GROWS: &str = r#"(module
  (import "be3:guest/host@0.1.0" "send" (func $send (param i32 i32)))
  (memory (export "memory") 1)
  (func (export "be3:guest/program@0.1.0#start"))
  (func (export "be3:guest/program@0.1.0#step")
    (i32.store8 (i32.const 0) (memory.grow (i32.const 16)))
    (call $send (i32.const 0) (i32.const 1)))
  (func (export "be3:guest/program@0.1.0#shutdown")))"#;

#[test]
fn a_memory_a_module_defines_grows_no_further_than_its_hosts_limit() {
    for (pages, grown) in [(17, 1), (16, 255)] {
        let host = host().with_memory_limit(pages << 16);
        let mut guest = host.load_bytes(GROWS.as_bytes()).unwrap();
        guest.start().unwrap();
        guest.step().unwrap();
        assert_eq!(
            guest.take_outbound(),
            [vec![grown]],
            "held to {pages} pages"
        );
    }
    let host = host().with_memory_limit(0);
    let refused = host
        .load_bytes(GROWS.as_bytes())
        .err()
        .expect("it is refused");
    assert!(refused.contains("past its limit of 0"), "{refused}");
}
