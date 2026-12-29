use super::*;
use crate::index::{BLOCK, Tier};

#[tokio::test]
async fn a_result_answers_until_an_output_is_evicted() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    // Room for three outputs and the three actions' Actions and Commands, each a block of the disk.
    let store = open(dir.path(), &clock, 9 * BLOCK, 0);
    let channel = serve(store.clone(), None).await;
    // Three versions of one output: the Commands differ only in the content hash in their output path.
    let mut actions = Vec::new();
    for version in 0..3u8 {
        let action = action(
            &store,
            &[
                "cc",
                &format!("buck-out/v2/art/root/x/__out__/{version:016x}/out"),
            ],
        )
        .await;
        let output = put(&store, &[version; 100]).await;
        clock.set(1000 + version as Time);
        action_cache(&channel)
            .update_action_result(re::UpdateActionResultRequest {
                action_digest: Some(action.digest()),
                action_result: Some(result_with(output)),
                ..Default::default()
            })
            .await
            .expect("stored");
        actions.push((action, output));
    }
    let get = |action: Key| {
        let channel = channel.clone();
        async move {
            action_cache(&channel)
                .get_action_result(re::GetActionResultRequest {
                    action_digest: Some(action.digest()),
                    ..Default::default()
                })
                .await
        }
    };
    assert_eq!(
        get(actions[0].0)
            .await
            .expect("held")
            .into_inner()
            .output_files[0]
            .digest,
        Some(actions[0].1.digest())
    );
    assert_eq!(store.state().bytes[Tier::Replaced as usize], BLOCK);

    // Past the size, the replaced version goes first, and its result with it; the current ones stay.
    clock.set(2000);
    put(&store, &[9; 200]).await;
    store.evict();
    assert_eq!(
        get(actions[0].0).await.expect_err("evicted").code(),
        tonic::Code::NotFound
    );
    get(actions[1].0).await.expect("held");
    get(actions[2].0).await.expect("held");
}
