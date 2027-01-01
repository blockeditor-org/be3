use be_host_stack::accounts::AccountError;

use super::a_sign_in_to_another_server_adds_its_account_while_one_waits_to_be_signed_in_to_again::signed_in;

/// What failed for the versions names the server it was asked of, so that an update of this app is
/// offered for its own server alone.
#[test]
fn a_link_to_anothers_server_of_another_build_offers_no_update_of_this_app() {
    let (mut stack, _) = signed_in("https://one.test");
    let error = || AccountError {
        other_build: true,
        ..AccountError::said("different versions")
    };
    let of = |stack: &crate::StackState| {
        let failed = stack.organization_error.clone();
        failed.expect("it is said why").other_build
    };

    let code = be_block_keys::InviteCode::generate();
    stack.open_invite(&be_host_stack::invite_link::link("https://two.test", &code));
    assert!(stack.joining.is_some(), "the link reads");
    stack.invitation_previewed(Err(error()));
    assert_eq!(of(&stack).as_deref(), Some("https://two.test"));

    stack.organization_answered(Ok(crate::OrganizationResult::Cached(Vec::new(), error())));
    assert_eq!(of(&stack).as_deref(), Some("https://one.test"));
}
