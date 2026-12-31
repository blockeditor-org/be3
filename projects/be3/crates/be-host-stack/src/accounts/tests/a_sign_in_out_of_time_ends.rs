use super::*;

/// A sign-in whose server has surely let go of it ends, whether the server is reached or not.
#[tokio::test]
async fn a_sign_in_out_of_time_ends() {
    let (_check_now, checks) = tokio::sync::mpsc::unbounded_channel();
    let ended = browser_login(
        "http://127.0.0.1:1".to_owned(),
        None,
        Some(begun(be_block_commit::now_milliseconds())),
        |_| (),
        checks,
        Box::pin(std::future::pending()),
    )
    .await;
    assert_eq!(
        ended.unwrap_err().message,
        "The sign-in ran out of time. Start it again."
    );
}
