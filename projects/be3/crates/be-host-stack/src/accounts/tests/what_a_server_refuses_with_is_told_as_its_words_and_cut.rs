use super::*;

/// A server the person was led to can't have the app say anything at length as its own words.
#[test]
fn what_a_server_refuses_with_is_told_as_its_words_and_cut() {
    let refused = |message: String| {
        AccountError::signing_in(ClientError::Refused(ErrorCode::PermissionDenied, message)).message
    };
    assert_eq!(
        refused("no accounts are made here".to_owned()),
        "The server says: no accounts are made here"
    );
    let long = refused("é".repeat(5000));
    assert!(long.starts_with("The server says: é") && long.ends_with("é…"));
    assert!(long.chars().count() < 250, "{long}");
}
