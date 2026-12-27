use super::*;

#[test]
fn a_trap_in_a_library_names_its_functions() {
    let library = root()
        .replacen("(module", "(module $counting", 1)
        .replace("(i32.mul (local.get 0) (i32.const 2))", "unreachable");
    let library = be_wasm_dylink::names::packed(&wat::parse_str(library).unwrap()).unwrap();
    let app = unplanned_app_on(&library);
    let app = be_wasm_dylink::planned(&app, std::slice::from_ref(&library)).unwrap();
    let mut app = host()
        .load_bytes_with_libraries(&app, |_| Ok(library.clone()))
        .unwrap();
    app.start().unwrap();
    let failure = app.step().unwrap_err();
    assert!(failure.contains("at counting.double (wasm://"), "{failure}");
}
