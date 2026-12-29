use super::*;

/// A folder made offline is set aside with the note in it, and what was changed in the folder since
/// is damaged. Discarding that lets go of it alone: the folder and the note are listed for what they
/// were set aside for after, and only discarding that lets go of both.
#[tokio::test]
async fn what_is_damaged_of_a_file_set_aside_goes_without_the_file_or_what_is_in_it() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let quota = crate::Aside::Refused(ErrorCode::OverQuota);
    let team = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let team = workspace(&laptop, "Team").await;
        laptop.write_waiting().unwrap();
        team
    };
    let (folder, inside) = {
        let offline = harness.offline(&owner, &file.open(), &store);
        let folder = note_offline(&offline, "folder", team).await;
        let inside = note_offline(&offline, "inside", folder).await;
        for block in [folder, inside] {
            assert!(offline.move_to_unsent(block, Some(quota)).unwrap());
        }
        let on = offline.local_head(folder);
        let changed = TextBlock::of("since");
        (offline.save(folder, &changed, on).await).unwrap();
        offline.write_waiting().unwrap();
        (folder, inside)
    };
    file.damage_waiting(folder, 0);

    let offline = harness.offline(&owner, &file.open(), &store);
    let listed = || {
        let unsent = offline.unsent().into_iter();
        let mut listed: Vec<_> = unsent
            .map(|unsent| (unsent.block, unsent.refused, unsent.made_in))
            .collect();
        listed.sort_by_key(|(block, ..)| *block != folder);
        listed
    };
    let damaged = Some(crate::Unsendable::Damaged);
    let set_aside = Some(crate::Unsendable::SetAside(quota));
    let note = (inside, set_aside, Some(folder));
    assert_eq!(listed(), [(folder, damaged, None), note]);

    let discarded = offline.discard_unsent(folder, damaged).unwrap();
    assert_eq!(discarded, [(folder, false)]);
    offline.replica_gone(folder);
    assert_eq!(listed(), [(folder, set_aside, None), note]);
    assert_eq!(text(&offline, folder).await, "folder");
    // The question still open from before asks for nothing that is listed now.
    assert!(offline.discard_unsent(folder, damaged).unwrap().is_empty());

    let discarded = offline.discard_unsent(folder, set_aside).unwrap();
    assert_eq!(discarded, [(folder, true), (inside, true)]);
    assert!(listed().is_empty());
    harness.stop().await;
}
