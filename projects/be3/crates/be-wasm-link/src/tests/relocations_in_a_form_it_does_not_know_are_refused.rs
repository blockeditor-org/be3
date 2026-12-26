use super::*;

#[test]
fn relocations_in_a_form_it_does_not_know_are_refused() {
    let module = |code: &str| {
        wat::parse_str(format!(
            r#"(module
                (import "env" "memory" (memory 1))
                (import "env" "__stack_pointer" (global $stack (mut i32)))
                (import "env" "__memory_base" (global $base i32))
                (func (export "__wasm_apply_data_relocs") {code})
                (data (global.get $base) "\08\00\00\00\08\00\00\00"))"#
        ))
        .unwrap()
    };
    let store = |offset: &str, addend: u32| {
        format!(
            "(i32.store {offset} (i32.add (i32.const 0) (global.get $base))
                (i32.add (global.get $base) (i32.const {addend})))"
        )
    };
    let known = store("", 8);
    assert_ne!(
        relocations::listed(&module(&known)).unwrap(),
        module(&known)
    );
    for (code, why) in [
        (
            store("", 12),
            "the word does not hold what is added to the base",
        ),
        (store("offset=4", 8), "the word is further on"),
        (format!("{known}{known}"), "the word is relocated twice"),
        (
            format!("{known}(i64.store (i32.const 0) (i64.const 0))"),
            "more follows the last word",
        ),
        (
            format!("{known}(memory.fill (i32.const 0) (i32.const 0) (i32.const 4))"),
            "more follows the last word",
        ),
        (
            "(i32.store (i32.add (i32.const 0) (global.get $base)) (global.get $stack))".to_owned(),
            "a global of the module's own is not another's symbol",
        ),
    ] {
        let error = relocations::listed(&module(&code)).expect_err(why);
        assert!(error.contains("does not know"), "{error}");
    }
}
