use super::*;

#[test]
fn a_trap_shows_its_functions_numbers_where_their_names_do_not_read() {
    let named = wat::parse_str(guest("unreachable")).unwrap();
    let mut packed = be_wasm_dylink::names::packed(&named).unwrap();
    let section = b"be3.names";
    let at = packed
        .windows(section.len())
        .position(|window| window == section)
        .unwrap();
    packed[at + section.len()..][..8].fill(0xff);
    assert!(be_wasm_dylink::names::unpacked(&packed).is_err());

    let mut app = host().load_bytes(&packed).unwrap();
    app.start().unwrap();
    let failure = app.step().unwrap_err();
    assert!(failure.contains("wasm-function["), "{failure}");
}
