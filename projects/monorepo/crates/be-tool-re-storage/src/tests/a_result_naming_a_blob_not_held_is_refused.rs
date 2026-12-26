use super::*;

#[tokio::test]
async fn a_result_naming_a_blob_not_held_is_refused() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    let channel = serve(open(dir.path(), &clock, 1 << 30, 0), None).await;
    let refused = action_cache(&channel)
        .update_action_result(re::UpdateActionResultRequest {
            action_digest: Some(Key::of(b"an action").digest()),
            action_result: Some(result_with(Key::of(b"never uploaded"))),
            ..Default::default()
        })
        .await
        .expect_err("refused");
    assert_eq!(refused.code(), tonic::Code::FailedPrecondition);
    let missing = action_cache(&channel)
        .get_action_result(re::GetActionResultRequest {
            action_digest: Some(Key::of(b"an action").digest()),
            ..Default::default()
        })
        .await
        .expect_err("no result");
    assert_eq!(missing.code(), tonic::Code::NotFound);
}
