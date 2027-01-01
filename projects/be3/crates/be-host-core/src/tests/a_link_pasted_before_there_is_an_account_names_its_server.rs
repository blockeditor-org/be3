use be_block_keys::InviteCode;
use be_host_stack::invite_link;

use super::*;

/// A link of each kind, pasted before there is an account, waits for one at the server it names,
/// in the place of the one before. What is no such link says so. An invitation that could not be
/// read as its server was not reached waits on, to be read again, and one a gateway keeps from
/// being read waits for its token. One that ended or that its server doesn't know waits no more, and
/// says why until the person leaves it.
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
    let first = stack.waiting_link().expect("it waits");
    assert!(first.reading);
    let refused = |gateway, passing| {
        Err(accounts::AccountError {
            message: "No.".to_owned(),
            gateway,
            passing,
            ..Default::default()
        })
    };
    let unread = |stack: &StackState| stack.waiting_link().and_then(|link| link.unread);
    stack.invitation_previewed(refused(true, true));
    assert_eq!(server(&stack), named);
    assert_eq!((unread(&stack), stack.link_error()), (None, None));
    stack.invitation_previewed(refused(false, true));
    assert_eq!(server(&stack), named);
    assert_eq!(unread(&stack).as_deref(), Some("No."));
    stack.leave_link();
    stack.preview_invite();
    let again = stack.waiting_link().expect("it waits still");
    assert!(again.reading && again.unread.is_none());
    assert_eq!(again.number, first.number);

    stack.invitation_previewed(refused(false, false));
    assert_eq!(server(&stack), None);
    assert_eq!(stack.link_error().as_deref(), Some("No."));
    stack.leave_link();
    assert_eq!(stack.link_error(), None);

    stack.open_link(&link(invite_link::link));
    assert_ne!(stack.waiting_link().expect("it waits").number, first.number);
    stack.invitation_previewed(Ok(accounts::InvitationPreview {
        organization_name: String::new(),
        inviter: String::new(),
        state: be_block_protocol::InvitationState::Expired,
    }));
    assert_eq!(server(&stack), None);
    let why = stack.link_error().expect("it says why");
    assert!(why.contains("expired"), "{why}");
}
