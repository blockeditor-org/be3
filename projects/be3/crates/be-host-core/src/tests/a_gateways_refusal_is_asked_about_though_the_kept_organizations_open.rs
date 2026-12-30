use super::a_sign_in_to_another_server_adds_its_account_while_one_waits_to_be_signed_in_to_again::signed_in;

/// The gateway in front of an account's server refuses the token this device holds, which kept the
/// account's organizations: they are listed as kept, and the person is asked for the token.
#[test]
fn a_gateways_refusal_is_asked_about_though_the_kept_organizations_open() {
    let (mut stack, account) = signed_in("https://one.test");

    stack.organization_answered(Ok(crate::OrganizationResult::Cached(
        Vec::new(),
        be_host_stack::accounts::AccountError {
            message: String::new(),
            invalid_token: false,
            gateway: true,
        },
    )));

    assert!(stack.organizations_loaded);
    let asked = stack.reauth.expect("the person is asked for the token");
    assert!(asked.gateway);
    assert_eq!(asked.account.id, account.id);
}
