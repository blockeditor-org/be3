use be_host_stack::accounts::LoginEvent;

use super::a_sign_in_to_another_server_adds_its_account_while_one_waits_to_be_signed_in_to_again::{
    session, signed_in,
};
use super::*;

/// A sign-in the server answered is forgotten only once its account is kept on the device: a run
/// that ends between the two, or a device that couldn't write it, goes on with it.
#[test]
fn a_sign_in_answered_is_kept_until_its_account_is() {
    let (mut stack, _) = signed_in("https://one.test");
    stack.submit_account(crate::AccountForm {
        remote: true,
        remote_url: "https://two.test".to_owned(),
        authorization: String::new(),
        display_name: String::new(),
    });
    stack.account_answered(LoginEvent::Begun(begun()));
    let kept = |stack: &StackState| stack.store.sign_in().expect("it is read").is_some();
    assert!(kept(&stack));

    let answered = stack.book.answered(
        &stack.store,
        LoginEvent::Finished(Ok(session("bob@two.test"))),
    );
    assert!(kept(&stack), "its account isn't kept yet");
    let Some(accounts::Answered::Finished(Ok(session), request)) = answered else {
        panic!("the sign-in finished");
    };
    assert!(stack.book.keep(&stack.store, session, &request).is_some());
    assert!(!kept(&stack));
}

fn begun() -> accounts::Begun {
    accounts::Begun {
        login: be_block_protocol::BrowserLogin {
            code: "code".to_owned(),
            secret: be_block_protocol::Secret("secret".to_owned()),
            interval: 3,
            expires: 600,
        },
        until: i64::MAX,
    }
}
