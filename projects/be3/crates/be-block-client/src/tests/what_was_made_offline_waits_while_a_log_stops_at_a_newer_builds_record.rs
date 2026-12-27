use super::*;

use be_type_workspace::FolderContent;

/// A folder and a note made offline in a workspace whose log then gains a record only a newer
/// build knows: nothing is set aside, as whether the key they are under is outdated is not known.
/// They go up once it reads.
#[tokio::test]
async fn what_was_made_offline_waits_while_a_log_stops_at_a_newer_builds_record() {
    let away = Away::start().await;
    let device = away.device();
    let folder = made_offline::<FolderContent>(&device, "Plans", away.team).await;
    let note = note_offline(&device, "written while away", folder).await;
    away.outdate().await;
    let last = away.owner.access_log(away.team).await.unwrap().pop();
    let relay = away.harness.relay();
    relay.serve_as_newer(Some(&last.unwrap().record));

    reconnect_through(&relay, &device, &away.member).await;
    for _ in 0..=crate::peer::WITHHELD_DRAINS {
        let drained = device.drain(|_| false).await.unwrap();
        assert!(
            drained
                .iter()
                .all(|outcome| matches!(outcome, Drained::Failed { .. })),
            "{drained:?}"
        );
    }
    assert!(device.unsent().is_empty());

    relay.serve_as_newer(None);
    let drained = device.drain(|_| false).await.unwrap();
    for block in [folder, note] {
        assert!(drained.contains(&Drained::Created { block }), "{drained:?}");
        served_under_current_keys(&away, block).await;
    }
    assert_eq!(text(&away.owner, note).await, "written while away");

    away.harness.stop().await;
}
