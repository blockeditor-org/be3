use super::*;

use be_type_workspace::FolderContent;

/// A note made offline in a folder, set aside as access was lost, waits to be restored once it is
/// given back: neither a damaged row of another block nor letting go of the workspace, not kept
/// offline, makes that a loss again, nor does a folder whose own summary is gone. Lost for good,
/// it is told as lost after the workspace is let go of too.
#[tokio::test]
async fn a_creation_set_aside_expires_only_where_a_summary_says_access_is_lost() {
    let mut away = Away::start().await;
    let file = RefsFile::new();
    let inside = BlockParent::Block(away.team);
    let folder = away.owner.create::<FolderContent>(inside).await.unwrap();
    let other = away.owner.create::<FolderContent>(inside).await.unwrap();
    away.refs = file.open();
    let online = away
        .harness
        .device(&away.member, &away.refs, &away.store)
        .await;
    for block in [away.team, folder, other] {
        online.summary(block).await.unwrap();
    }
    online.refresh_keys(None).await.unwrap();
    drop(online);

    let device = away.device();
    let note = note_offline(&device, "written while away", folder).await;
    away.grant(Access::View).await;
    away.back(&device).await;
    device.drain(|_| false).await.unwrap();
    device.summary(folder).await.unwrap();
    let lost = |device: &Peer<MemoryStore>| {
        let unsent = device.unsent();
        assert_eq!(unsent.len(), 1, "{unsent:?}");
        assert_eq!(unsent[0].block, note);
        (unsent[0].access.is_some(), unsent[0].lost())
    };
    assert_eq!(lost(&device), (true, true));
    assert!(device.forget_offline(|_| false).unwrap() > 0);
    assert_eq!(lost(&device), (true, true), "a real loss still expires");

    away.grant(Access::Edit).await;
    for block in [away.team, folder, other] {
        device.summary(block).await.unwrap();
    }
    assert_eq!(lost(&device), (true, false));
    device.write_waiting().unwrap();
    drop(device);

    let damage = |away: &mut Away, block: Uuid| {
        away.refs = refs::RefsDb::memory();
        let damaged = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "UPDATE refs SET value = X'ff' WHERE kind = ?1 AND key = ?2",
                rusqlite::params![
                    refs::Table::Summary.code(),
                    be_wasm_schema::encode(&block).unwrap()
                ],
            )
            .unwrap();
        assert_eq!(damaged, 1);
        away.refs = file.open();
    };
    damage(&mut away, other);
    let device = away.device();
    assert!(device.kept_summary(other).is_none(), "listed again");
    assert_eq!(lost(&device), (true, false));
    drop(device);

    let device = away.device();

    device.forget_offline(|_| false).unwrap();
    assert_eq!(lost(&device), (true, false));
    device.write_waiting().unwrap();
    drop(device);

    damage(&mut away, folder);
    let device = away.device();
    assert_eq!(lost(&device), (false, false), "not known is not lost");
    let unsent = &device.unsent()[0];
    assert!(device.expire_unsent(unsent).unwrap().is_empty());
    away.back(&device).await;
    device.summary(folder).await.unwrap();
    assert_eq!(device.restore_unsent(note).unwrap(), [note]);
    device.summary(away.team).await.unwrap();
    device.refresh_keys(None).await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(text(&away.owner, note).await, "written while away");
    away.harness.stop().await;
}
