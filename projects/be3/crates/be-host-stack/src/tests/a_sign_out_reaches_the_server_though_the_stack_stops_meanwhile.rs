use super::*;

/// Signing out stops the stack, which closes the connection the account's requests share. The
/// server ends the sign-in all the same, though that connection had gone silent.
#[test]
fn a_sign_out_reaches_the_server_though_the_stack_stops_meanwhile() {
    let harness = Harness::relayed();
    harness.connect();
    let (url, token) = (harness.url.clone(), harness.token.clone());

    harness.relay().stall();
    runtime().block_on(async {
        let mut signing_out =
            std::pin::pin!(crate::accounts::logout(url.clone(), token.clone(), None));
        assert!(futures_util::poll!(signing_out.as_mut()).is_pending());
        stop_now();
        signing_out.await.expect("the server ends the sign-in");
    });

    let refused = runtime().block_on(crate::accounts::organizations(url, token));
    assert!(refused.is_err(), "the server no longer takes the token");
}
