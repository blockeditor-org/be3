use super::*;

/// The newest entries of a log are the newest whether this device never heard of it, knows how
/// long it is, or last heard of it when it was shorter. The device answers them itself from then
/// on, and offline too; of a log it never read, offline, it cannot tell them, not even that there
/// are none.
#[tokio::test]
async fn the_end_of_a_log_is_read_from_the_length_this_device_last_heard() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;
    let phone = harness.second(&owner).await;
    let mut said = 0_u64;
    for (more, why) in [
        (0, "an empty log"),
        (2, "a log shorter than what is asked for"),
        (5, "a log that grew"),
        (0, "a log as long as this device knows it"),
    ] {
        for _ in 0..more {
            let along = be_block_content::Along::default();
            owner
                .append(chat, "test.app", &said.to_be_bytes(), along)
                .await
                .unwrap();
            said += 1;
        }
        let read = phone.read_log_tail(chat, 3).await.unwrap();
        let seqs: Vec<u64> = read.entries.iter().map(|entry| entry.entry.seq).collect();
        let newest: Vec<u64> = (said.saturating_sub(3)..said).collect();
        assert_eq!((read.head.size, seqs), (said, newest), "{why}");
        let kept = phone.kept_log_tail(chat, 3);
        assert_eq!(kept.is_some(), said > 0, "{why}");
        assert!(
            kept.is_none_or(|kept| kept.entries == read.entries),
            "{why}"
        );
    }
    harness.stop().await;
}
