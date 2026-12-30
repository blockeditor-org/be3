use be_host_stack::accounts::{LoginEvent, Session};

use super::*;

/// An account's session ends while an account at another server is being added: what that
/// server answers is the account added there, never the one to sign in to again, whose server
/// would be handed the other's token.
#[test]
fn a_sign_in_to_another_server_adds_its_account_while_one_waits_to_be_signed_in_to_again() {
    let (mut stack, account) = signed_in("https://one.test");
    stack.submit_account(crate::AccountForm {
        remote: true,
        remote_url: "https://two.test".to_owned(),
        authorization: String::new(),
        display_name: String::new(),
    });
    stack.begin_reauth(false);

    stack.account_answered(LoginEvent::Finished(Ok(session("bob@two.test"))));

    let added = stack
        .book
        .accounts()
        .iter()
        .find(|kept| kept.email == "bob@two.test");
    let added = added.expect("the account signed in to is added").clone();
    assert_eq!(
        added.server,
        ServerLocation::Remote("https://two.test".to_owned())
    );
    assert_eq!(stack.account.id, added.id, "and opened");
    assert_eq!(stack.account.token, "a token of bob@two.test");
    let kept = stack
        .book
        .accounts()
        .iter()
        .find(|kept| kept.id == account.id);
    assert_eq!(kept.map(|kept| kept.token.as_str()), Some("a token"));
}

/// The stack signed in to an account at `server`.
pub(super) fn signed_in(server: &str) -> (StackState, SavedAccount) {
    let store = AccountStore::open(":memory:").expect("the accounts open");
    let account = SavedAccount {
        server: ServerLocation::Remote(server.to_owned()),
        id: Uuid::now_v7(),
        email: "ada@one.test".to_owned(),
        name: "Ada".to_owned(),
        token: "a token".to_owned(),
        last_organization_id: None,
        authorization: None,
    };
    store.save_account(&account).expect("the account is kept");
    store.set_active_account(&account).expect("and open");
    let stack = StackState::open(store, false).expect("the stack's state opens");
    assert!(stack.signed_in);
    (stack, account)
}

pub(super) fn session(email: &str) -> Session {
    Session {
        account: Uuid::now_v7(),
        email: email.to_owned(),
        display_name: "Bob".to_owned(),
        token: format!("a token of {email}"),
    }
}
