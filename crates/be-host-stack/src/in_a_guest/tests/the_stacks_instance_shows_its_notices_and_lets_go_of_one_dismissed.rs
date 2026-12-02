use be_wasm_stack_api::CoreCommand;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// The stack's notices reach whoever watches `notices`, each with the report it offers to copy,
/// and one dismissed (`dismiss-notice`) goes: the guest's fake core (`fake-core`) shows one for
/// each command.
#[test]
fn the_stacks_instance_shows_its_notices_and_lets_go_of_one_dismissed() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-notices-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    std::fs::write(directory.join("fake-core"), b"").expect("the fake core is asked for");
    let mut served = Served::new(directory.clone());

    let watched = stack::notices(&mut served.connection, 0);
    let none = served.answer(watched);
    assert!(none.shown.is_empty(), "nothing is shown yet, got {none:?}");

    let asked = stack::ask_core(&mut served.connection, CoreCommand::CheckSignIn);
    served.answer(asked);
    let watched = stack::notices(&mut served.connection, none.generation);
    let shown = served.answer(watched);
    let [notice] = shown.shown.as_slice() else {
        panic!("one notice is shown, got {shown:?}");
    };
    assert_eq!(notice.message, "The fake core was asked.");
    assert_eq!(notice.report.as_deref(), Some("what failed"));
    assert!(notice.failure, "a report of what failed is a failure");

    let dismissed = stack::dismiss_notice(&mut served.connection, notice.id);
    served.answer(dismissed);
    let watched = stack::notices(&mut served.connection, shown.generation);
    let gone = served.answer(watched);
    assert!(
        gone.shown.is_empty(),
        "the notice dismissed goes, got {gone:?}"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
