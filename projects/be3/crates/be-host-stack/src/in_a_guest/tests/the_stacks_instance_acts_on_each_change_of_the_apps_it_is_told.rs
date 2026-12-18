use be_wasm_stack_api::{stack::embed as stack};
use be_wasm_host_types::{Lifecycle};

use super::*;

/// What happens to the app (`lifecycle`) reaches the instance's stack, which acts on each change
/// as be-host's own stack does (`be_host_stack::lifecycle`): each is heard, whether or not a
/// stack runs.
#[test]
fn the_stacks_instance_acts_on_each_change_of_the_apps_it_is_told() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-lifecycle-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let mut served = Served::new(directory.clone());
    assert_eq!(served.report("lifecycle"), "heard 0 0 0");
    for change in [
        Lifecycle::Background,
        Lifecycle::Foreground,
        Lifecycle::Hurried,
        Lifecycle::Foreground,
    ] {
        let told = stack::lifecycle(&mut served.connection, change);
        served.answer(told);
    }
    assert_eq!(served.report("lifecycle"), "heard 1 2 1");
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
