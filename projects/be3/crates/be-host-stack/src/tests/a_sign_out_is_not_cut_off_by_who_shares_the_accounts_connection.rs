use super::*;

/// A stack that connects again as the person signs out shares the account's connection, and closes
/// it as it stops: the sign-out, asked on one of its own, reaches the server all the same.
#[test]
fn a_sign_out_is_not_cut_off_by_who_shares_the_accounts_connection() {
    let harness = Harness::start();
    let (url, token) = (harness.url.clone(), harness.token.clone());
    let stopping = async {
        let clock = be_block_client::Clock::real();
        // Refused once the server took the sign-out.
        if let Ok(link) = crate::link::signed_in(&url, &token, &clock).await {
            link.connection.close();
        }
    };
    let signing_out = crate::accounts::logout(url.clone(), token.clone(), None);
    // The sign-out first, so the other waits for whatever connection it makes to share.
    let (signed_out, ()) = runtime().block_on(futures_util::future::join(signing_out, stopping));
    signed_out.expect("the server ends the sign-in");

    let refused = runtime().block_on(crate::accounts::organizations(url, token));
    assert!(refused.is_err(), "the server no longer takes the token");
}
