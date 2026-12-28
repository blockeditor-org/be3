use super::*;

/// What waits for a refusal to pass is asked again for ever.
#[test]
fn a_rate_passes_by_itself_and_a_limit_on_how_much_there_may_be_does_not() {
    let refused = |code| ClientError::Refused(code, String::new());
    assert!(refused(ErrorCode::SlowDown).is_for_now());
    assert!(!refused(ErrorCode::OverQuota).is_for_now());
}
