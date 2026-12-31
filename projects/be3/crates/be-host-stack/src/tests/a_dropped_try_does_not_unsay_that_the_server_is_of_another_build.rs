use be_block_client::ClientError;

/// Tries that never got as far as the server's greeting say nothing of its build, so the notice
/// of it stays as it is; a refusal, which comes past the greeting, ends it.
#[test]
fn a_dropped_try_does_not_unsay_that_the_server_is_of_another_build() {
    let shared = std::sync::Arc::new(std::sync::Mutex::new(crate::Shared::default()));
    let after = |error: ClientError| {
        crate::worker::note_refused(&shared, &error);
        let held = shared.lock();
        held.expect("held by this test alone").other_build
    };
    assert!(!after(ClientError::Disconnected("dropped".into())));
    assert!(after(ClientError::Incompatible {
        ours: "ours".into(),
        theirs: "theirs".into(),
    }));
    assert!(after(ClientError::Disconnected("dropped".into())));
    assert!(after(ClientError::TimedOut("connecting")));
    assert!(after(ClientError::Gateway { token: true }));
    assert!(after(ClientError::NoBuild("no build".into())));
    assert!(!after(ClientError::Refused(
        be_block_protocol::ErrorCode::InvalidCredentials,
        String::new(),
    )));
}
