use super::*;

#[test]
fn relocations_in_a_form_it_does_not_know_are_refused() {
    let module = |addend: u32| {
        wat::parse_str(format!(
            r#"(module
                (import "env" "memory" (memory 1))
                (import "env" "__stack_pointer" (global $stack (mut i32)))
                (import "env" "__memory_base" (global $base i32))
                (func (export "__wasm_apply_data_relocs")
                    (i32.store (i32.add (i32.const 0) (global.get $base))
                        (i32.add (global.get $base) (i32.const {addend}))))
                (data (global.get $base) "\08\00\00\00"))"#
        ))
        .unwrap()
    };
    assert_ne!(relocations::listed(&module(8)).unwrap(), module(8));
    // The word does not hold what is added to the base, so the list would lose it.
    let error = relocations::listed(&module(12)).unwrap_err();
    assert!(error.contains("does not know"), "{error}");
}
