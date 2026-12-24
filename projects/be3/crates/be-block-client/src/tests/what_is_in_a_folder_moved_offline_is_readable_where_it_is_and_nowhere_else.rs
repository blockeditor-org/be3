use super::*;

use be_type_workspace::FolderContent;

/// Notes made offline in folders of one workspace, the folders then moved, offline too, whether
/// once, twice, there and back, with a folder around them or over a restart: each is sealed for
/// those of the workspace it is in now, and for no one else.
#[tokio::test]
async fn what_is_in_a_folder_moved_offline_is_readable_where_it_is_and_nowhere_else() {
    let away = Away::start().await;
    let harness = &away.harness;
    let other = workspace(&away.owner, "Other").await;
    let member = away.member.account();
    let of_team = harness.member(&away.owner, "team@example.com").await;
    let of_other = harness.member(&away.owner, "other@example.com").await;
    for (workspace, account) in [
        (other, member),
        (other, of_other.account()),
        (away.team, of_team.account()),
    ] {
        let public = away.owner.verified_identity(account).unwrap();
        away.owner
            .share(workspace, account, Access::Edit, &public)
            .await
            .unwrap();
    }
    let laptop = harness.device(&away.member, &away.refs, &away.store).await;
    laptop.summary(other).await.unwrap();
    laptop.refresh_keys(None).await.unwrap();
    drop(laptop);

    let (team, other) = (BlockParent::Block(away.team), BlockParent::Block(other));
    let cases: [(&str, &[BlockParent], &[BlockParent], bool); 5] = [
        ("once", &[other], &[], true),
        ("twice", &[BlockParent::Root, other], &[], true),
        ("back", &[other, team], &[], false),
        ("after a restart", &[], &[other], true),
        (
            "again after a restart",
            &[BlockParent::Root],
            &[other],
            true,
        ),
    ];
    let device = away.device();
    let mut made = Vec::new();
    for (name, before, after, moved) in cases {
        let folder = made_offline::<FolderContent>(&device, name, away.team).await;
        let inner = made_offline::<FolderContent>(&device, "inner", folder).await;
        let notes = [
            note_offline(&device, name, folder).await,
            note_offline(&device, name, inner).await,
        ];
        for parent in before {
            device.set_parent(folder, *parent).await.unwrap();
        }
        made.push((name, folder, notes, after, moved));
    }
    drop(device);
    let device = away.device();
    for (_, folder, _, after, _) in &made {
        for parent in *after {
            device.set_parent(*folder, *parent).await.unwrap();
        }
    }
    away.back(&device).await;
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.drain(|_| false).await.unwrap(), []);
    assert!(device.unsent().is_empty(), "{:?}", device.unsent());

    for (name, folder, notes, _, moved) in made {
        let (inside, outside) = match moved {
            true => (&of_other, &of_team),
            false => (&of_team, &of_other),
        };
        inside.refresh_keys(None).await.unwrap();
        outside.refresh_keys(None).await.unwrap();
        for note in notes {
            assert_eq!(text(inside, note).await, name);
            assert!(outside.summary(note).await.is_err(), "{name}");
        }
        for block in notes.into_iter().chain([folder]) {
            let held = outside
                .keys()
                .keys_of(block, be_block_protocol::KeyKind::Data);
            assert!(held.is_empty(), "{name}: a key opens to someone outside");
        }
    }

    away.harness.stop().await;
}
