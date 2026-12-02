use std::sync::{Arc, Mutex};

use super::*;

/// With no stack running, a command that waits on a stack's answer is answered at once with a
/// refusal, rather than never: a contact link, the organization's members, and a revision
/// request, which is refused as what it asked.
#[test]
fn a_command_that_needs_a_running_stack_is_refused_at_once_without_one() {
    assert!(
        running_organization().is_none(),
        "no stack runs in this test"
    );
    let answers = Arc::new(Mutex::new(Vec::new()));

    let heard = Arc::clone(&answers);
    make_contact_link(None, move |made| {
        heard.lock().unwrap().push(format!("link {made:?}"));
    });
    let heard = Arc::clone(&answers);
    list_members(Box::new(move |listed| {
        heard
            .lock()
            .unwrap()
            .push(format!("members {:?}", listed.map(|_| ())));
    }));
    let heard = Arc::clone(&answers);
    revisions::request(Uuid::new_v4(), revisions::Asked::List, move |answered| {
        let listed = match answered {
            revisions::Answered::Listed(listed) => listed.map(|_| ()),
            other => panic!("a list is answered as a list, got {other:?}"),
        };
        heard.lock().unwrap().push(format!("revisions {listed:?}"));
    });

    assert_eq!(
        *answers.lock().unwrap(),
        [
            "link Err(\"Open an organization first.\")",
            "members Err(\"Open an organization first.\")",
            "revisions Err(\"Open an organization first.\")",
        ]
    );
}
