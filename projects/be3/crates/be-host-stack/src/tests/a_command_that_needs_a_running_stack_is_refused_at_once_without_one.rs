use futures_util::FutureExt;

use super::*;

/// With no stack running, a command that waits on a stack's answer is answered at once with a
/// refusal, rather than never: one the server answers, and one the worker's loop does.
#[test]
fn a_command_that_needs_a_running_stack_is_refused_at_once_without_one() {
    assert!(
        running_organization().is_none(),
        "no stack runs in this test"
    );
    let made = make_contact_link(None).now_or_never();
    let listed = revisions::list(Uuid::new_v4()).now_or_never();

    assert_eq!(
        [format!("link {made:?}"), format!("revisions {listed:?}")],
        [
            "link Some(Err(\"Open an organization first.\"))",
            "revisions Some(Err(\"Open an organization first.\"))",
        ]
    );
}
