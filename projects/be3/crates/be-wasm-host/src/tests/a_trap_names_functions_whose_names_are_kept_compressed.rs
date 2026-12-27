use super::*;

/// As a release build ships its modules (`package-tools names`).
#[test]
fn a_trap_names_functions_whose_names_are_kept_compressed() {
    let source = r#"(module $counter
        (import "env" "memory" (memory 1 4))
        (func $counter::overflowed (param i32) (if (local.get 0) (then unreachable)))
        (func $counter::count (call $counter::overflowed (i32.const 1)))
        (func (export "be3:guest/program@0.1.0#start"))
        (func (export "be3:guest/program@0.1.0#shutdown"))
        (func $step (export "be3:guest/program@0.1.0#step") (call $counter::count))
    )"#;
    let named = wat::parse_str(source).unwrap();
    let packed = be_wasm_dylink::names::packed(&named).unwrap();
    let mut app = host().load_bytes(&packed).unwrap();
    app.start().unwrap();

    let failure = app.step().unwrap_err();

    let functions: Vec<&str> = failure
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("at ")?.split(" (").next())
        .take(3)
        .collect();
    assert_eq!(
        functions,
        [
            "counter.counter::overflowed",
            "counter.counter::count",
            "counter.step"
        ],
        "{failure}"
    );
    assert_eq!(be_wasm_dylink::names::unpacked(&packed).unwrap(), named);
}
