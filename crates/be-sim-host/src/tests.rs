use be_sdk_root_testing::{CORE_SHOWS, SESSION_SHOWN, STACK_ACCOUNT, STARTS_STACK};

use super::*;

mod a_root_in_the_test_host_is_driven_by_target_and_painted;
mod a_root_in_the_test_host_spawns_the_block_stack_and_adds_an_account_through_it;
mod be_root_reaches_its_account_picker_in_a_settle_the_same_every_run;
mod the_network_reaches_the_server_alike_one_at_a_time_and_in_parallel;
mod the_root_the_stack_and_its_app_give_the_same_trace_one_at_a_time_and_in_parallel;

/// The root built on be-sdk-root (crates/be-sdk-root-testing), staged as an app.
const ROOT: &str = "be3.root-testing";

/// Frames the stack's instance is given to start, add the account and open its organization.
const FRAMES: usize = 600;

/// Starts the test root, has it spawn the stack's instance (F6), add a local account through it
/// and open its organization, and draws frames until the root says the instance shows a session
/// of it: the host, and the frames it drew.
fn stack_started(setup: Setup) -> (SimHost, usize) {
    let mut host = SimHost::root(ROOT, setup).expect("the root starts");
    host.frame(false).expect("the root draws");
    let starts = STARTS_STACK.name().expect("the key has a name");
    host.key(&starts).expect("the root takes input");
    host.wait_page(&format!("{CORE_SHOWS}{STACK_ACCOUNT}"), FRAMES)
        .expect("the instance lists the account the root added through it");
    host.wait_page(SESSION_SHOWN, FRAMES)
        .expect("the instance shows a session of the organization the root opened");
    let frames = host.frames() as usize;
    (host, frames)
}
