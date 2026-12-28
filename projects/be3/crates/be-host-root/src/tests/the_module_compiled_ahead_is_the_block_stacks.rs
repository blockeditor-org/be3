use super::*;

#[test]
fn the_module_compiled_ahead_is_the_block_stacks() {
    assert_eq!(BLOCK_STACK, be_wasm_stack_api::STAGED_ENTRY);
}
