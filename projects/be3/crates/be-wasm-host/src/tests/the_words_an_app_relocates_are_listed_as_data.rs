use super::*;

/// More than two of the pieces the list is read in.
const WORDS: usize = 2500;

#[test]
fn the_words_an_app_relocates_are_listed_as_data() {
    let root = wat::parse_str(root()).unwrap();
    // Every other word points into the app's data and its table, as lld relocates them, and the
    // last is where the root's `counter` is.
    let base = |word: usize| match word.is_multiple_of(2) {
        true => "$memory_base",
        false => "$table_base",
    };
    let stores: String = (0..WORDS)
        .map(|word| {
            format!(
                "(i32.store (i32.add (i32.const {}) (global.get $memory_base))
                    (i32.add (global.get {}) (i32.const {word})))",
                word * 4,
                base(word),
            )
        })
        .collect();
    let data: String = (0..WORDS as u32)
        .flat_map(u32::to_le_bytes)
        .map(|byte| format!("\\{byte:02x}"))
        .collect();
    // In two segments, as unoptimised code has them.
    let (data, more) = data.split_at(WORDS / 2 * 4 * "\\00".len());
    let app = format!(
        r#"(module
            (import "env" "memory" (memory 1 4))
            (import "env" "__indirect_function_table" (table 0 funcref))
            (import "env" "__stack_pointer" (global $stack (mut i32)))
            (import "env" "__memory_base" (global $memory_base i32))
            (import "env" "__table_base" (global $table_base i32))
            (import "GOT.mem" "counter" (global $counter (mut i32)))
            (global (export "__be3_lib_0_{identity}") i32 (i32.const 0))
            (global (export "__be3_dylink_{size}_2_1_0") i32 (i32.const 0))
            (func (export "__wasm_apply_data_relocs")
                {stores}
                (i32.store (i32.add (i32.const {after}) (global.get $memory_base))
                    (global.get $counter)))
            (func (export "be3:guest/program@0.1.0#start") (local $word i32)
                (loop $words
                    (if (i32.ne
                            (i32.load (i32.add (global.get $memory_base)
                                (i32.shl (local.get $word) (i32.const 2))))
                            (i32.add (local.get $word)
                                (select (global.get $table_base) (global.get $memory_base)
                                    (i32.and (local.get $word) (i32.const 1)))))
                        (then unreachable))
                    (local.set $word (i32.add (local.get $word) (i32.const 1)))
                    (br_if $words (i32.lt_u (local.get $word) (i32.const {WORDS}))))
                (if (i32.ne
                        (i32.load (i32.add (global.get $memory_base) (i32.const {after})))
                        (i32.const 2048))
                    (then unreachable)))
            (func (export "be3:guest/program@0.1.0#shutdown"))
            (func (export "be3:guest/program@0.1.0#step"))
            (data (global.get $memory_base) "{data}")
            (data (i32.add (global.get $memory_base) (i32.const {middle})) "{more}"))"#,
        identity = be_wasm_dylink::identity(&root),
        size = WORDS * 4 + 4,
        after = WORDS * 4,
        middle = WORDS / 2 * 4,
    );
    let app = wat::parse_str(app).unwrap();
    let listed = be_wasm_link::relocations::listed(&app).unwrap();
    // Each word's 15 bytes of code or so became 4 of data.
    assert!(listed.len() + WORDS * 9 < app.len(), "{}", listed.len());

    for app in [app, listed] {
        let app = be_wasm_dylink::planned(&app, std::slice::from_ref(&root)).unwrap();
        host()
            .load_bytes_with_libraries(&app, |_| Ok(root.clone()))
            .unwrap()
            .start()
            .unwrap();
    }
}
