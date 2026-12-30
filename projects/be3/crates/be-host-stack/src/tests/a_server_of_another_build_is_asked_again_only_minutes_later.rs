use be_block_client::ClientError;

use super::*;

/// Nothing but an update makes a server of another build one of this, so it is asked seldom.
#[test]
fn a_server_of_another_build_is_asked_again_only_minutes_later() {
    let refused = ClientError::Incompatible {
        ours: "ours".to_owned(),
        theirs: "theirs".to_owned(),
    };
    assert!(crate::worker::retry_delay(&refused, 0) >= Duration::from_secs(120));
    assert!(
        crate::worker::retry_delay(&ClientError::Disconnected("gone".to_owned()), 0)
            <= Duration::from_secs(1)
    );
}
