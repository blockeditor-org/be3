use be_block_keys::InviteCode;
use be_host_stack::invite_link;

use super::*;

/// A link of each kind, pasted before there is an account, waits for one at the server it names,
/// in the place of the one before. What is no such link says so. An invitation the server's gateway
/// lets nobody read yet waits on, while one that can't be read otherwise is let go of.
#[test]
fn a_link_pasted_before_there_is_an_account_names_its_server() {
    let store = AccountStore::open(":memory:").expect("the accounts open");
    let mut stack = StackState::open(store, false).expect("the stack's state opens");
    let link =
        |of: fn(&str, &InviteCode) -> String| of("https://one.test", &InviteCode::generate());
    let server = |stack: &StackState| stack.waiting_link().map(|link| link.server);
    let named = Some(Some("https://one.test".to_owned()));

    for of in [
        invite_link::share_link,
        invite_link::link,
        invite_link::contact_link,
    ] {
        stack.open_link(&link(of));
        assert_eq!(server(&stack), named);
        assert_eq!(stack.link_error, None);
    }
    assert!(stack.joining.is_none(), "the contact link took its place");

    for none in [
        "https://one.test/#files",
        "hello",
        "https://one.test/#share/x",
    ] {
        stack.open_link(none);
        assert!(stack.link_error.is_some(), "{none}");
    }

    stack.open_link(&link(invite_link::link));
    let refused = |gateway| {
        Err(accounts::AccountError {
            message: "No.".to_owned(),
            gateway,
            ..Default::default()
        })
    };
    stack.invitation_previewed(refused(true));
    assert_eq!(server(&stack), named);
    assert_eq!(stack.link_error, None);
    stack.invitation_previewed(refused(false));
    assert_eq!(server(&stack), None);
    assert_eq!(stack.link_error.as_deref(), Some("No."));
}
