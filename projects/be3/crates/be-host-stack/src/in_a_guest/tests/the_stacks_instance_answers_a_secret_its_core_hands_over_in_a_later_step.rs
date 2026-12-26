use be_wasm_stack_api::CoreSecret;
use be_wasm_stack_api::SecretCommand;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// A secret the stack's core hands over in a step after the one `make-secret` was asked in is
/// answered, though nothing the instance shows changes with it: the guest's fake core
/// (`fake-core`) hands each one over on its next step and never changes its view.
#[test]
fn the_stacks_instance_answers_a_secret_its_core_hands_over_in_a_later_step() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-later-secret-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    std::fs::write(directory.join("fake-core"), b"").expect("the fake core is asked for");
    let mut served = Served::new(directory.clone());

    let asked = stack::make_secret(&mut served.connection, SecretCommand::PairingCode);
    let Some(CoreSecret::Code(code)) = served.answer(asked) else {
        panic!("the code is handed over");
    };
    assert_eq!(code.as_str(), Some("123456"));
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
