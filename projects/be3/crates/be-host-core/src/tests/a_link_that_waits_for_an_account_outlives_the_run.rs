use be_block_keys::InviteCode;
use be_host_stack::accounts::LoginEvent;
use be_host_stack::invite_link;

use super::a_sign_in_answered_is_kept_until_its_account_is::begun;
use super::*;

/// The app closes while the person approves a sign-in begun for a link of each kind: the next run
/// goes on with the sign-in and the link. Cancelling the sign-in lets go of both.
#[test]
fn a_link_that_waits_for_an_account_outlives_the_run() {
    for of in [
        invite_link::link,
        invite_link::contact_link,
        invite_link::share_link,
    ] {
        let kept = data_directory().join("accounts.sqlite3");
        let open = || {
            let store = AccountStore::open(&kept).expect("the accounts open");
            StackState::open(store, false).expect("the stack's state opens")
        };
        let mut stack = open();
        stack.open_link(&of("https://one.test", &InviteCode::generate()));
        stack.submit_account(crate::AccountForm {
            url: "https://one.test".to_owned(),
            authorization: String::new(),
        });
        stack.account_answered(LoginEvent::Begun(begun()));
        drop(stack);

        let mut next = open();
        next.resume_sign_in();
        assert!(next.book.signing_in().is_some());
        let link = next.waiting_link().expect("the link waits");
        assert_eq!(link.server.as_deref(), Some("https://one.test"));
        next.core_command(CoreCommand::CancelSignIn);
        drop(next);

        let mut last = open();
        last.resume_sign_in();
        assert!(last.waiting_link().is_none() && last.book.signing_in().is_none());
    }
}
