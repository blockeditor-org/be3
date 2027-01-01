use super::*;

/// `be` with proxy credentials holds no token: it greets the server with none, and the account
/// token the proxy injects into the request's Authorization header signs it in. Without that
/// header it is refused.
#[tokio::test]
async fn be_signs_in_with_only_an_injected_authorization_header() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (mut settings, account, _) = agent(&harness, &owner, None).await;
    let token = std::mem::take(&mut settings.token);

    let refused = crate::session::connect(&settings).await;
    assert!(
        refused.is_err(),
        "be signed in with neither a token nor an injected header"
    );

    let proxy = proxy::injecting(harness.address, token, true).await;
    settings.server = format!("http://{proxy}");
    let peer = crate::session::connect(&settings)
        .await
        .expect("the injected header signs be in");
    assert_eq!(peer.account(), account);
    harness.stop().await;
}
