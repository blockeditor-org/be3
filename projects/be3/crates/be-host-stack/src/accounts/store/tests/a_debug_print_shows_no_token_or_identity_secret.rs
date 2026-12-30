use super::*;

/// What is kept for an account prints, as any `Debug` might end up in a log, without its token,
/// its gateway's or its identity secret.
#[test]
fn a_debug_print_shows_no_token_or_identity_secret() {
    let saved = account(
        ServerLocation::Remote("https://be.example".into()),
        "a@example",
    );
    let printed = format!(
        "{saved:?} {:?} {:?}",
        AccountWrite::SetIdentity(saved.clone(), [0xab; 32]),
        AccountWrite::SetGateway(saved.server.clone(), "c2VjcmV0".to_owned())
    );
    assert!(printed.contains("a@example"));
    for secret in [saved.token.as_str(), "c2VjcmV0", "171, 171"] {
        assert!(
            !printed.contains(secret),
            "{secret} shows in a debug print: {printed}"
        );
    }
}
