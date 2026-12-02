use be_wasm_stack_api::CoreCommand;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// The pages the stack's core asks to open reach whoever waits on `pages`, which the root
/// opens through its host: the guest's fake core (`fake-core`) asks to open one for each
/// command, and changes nothing it shows.
#[test]
fn the_stacks_instance_hands_over_the_pages_its_core_asks_to_open() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-pages-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    std::fs::write(directory.join("fake-core"), b"").expect("the fake core is asked for");
    let mut served = Served::new(directory.clone());

    let waiting = stack::sign_in_pages(&mut served.connection);
    let asked = stack::ask_core(&mut served.connection, CoreCommand::CheckSignIn);
    served.answer(asked);
    assert_eq!(
        served.answer(waiting),
        ["https://example.com/sign-in"],
        "the page asked for is handed over"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
