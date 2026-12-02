use super::*;
use be_block_client::ClientError;
use be_block_protocol::ErrorCode;

/// A `THUMBNAIL` naming a block that is gone, or that this account may not read, names no
/// thumbnail, and the next picture makes one in its place. Any other refusal of the check (the
/// server busy, its storage failing, a sign-in lapsed) is a check not made: a write fails rather
/// than make a second thumbnail beside one it could not see.
#[test]
fn only_a_gone_or_unreadable_block_named_as_a_thumbnail_names_none() {
    let refused = |code| ClientError::Refused(code, String::new());
    for code in [ErrorCode::BlockNotFound, ErrorCode::PermissionDenied] {
        assert!(thumbnails::names_none(&refused(code)), "{code:?}");
    }
    for code in [
        ErrorCode::SlowDown,
        ErrorCode::Storage,
        ErrorCode::NotAuthenticated,
        ErrorCode::InvalidRequest,
        ErrorCode::OverQuota,
    ] {
        assert!(!thumbnails::names_none(&refused(code)), "{code:?}");
    }
    assert!(!thumbnails::names_none(&ClientError::Disconnected(
        "offline".to_owned()
    )));
    assert!(!thumbnails::names_none(&ClientError::TimedOut("a read")));
}
