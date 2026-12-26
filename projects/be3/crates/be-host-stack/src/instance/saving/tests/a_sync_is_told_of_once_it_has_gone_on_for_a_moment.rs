use super::*;

/// What `saving` says with the changes saved and `sync` as given, `losing` of them unsent.
fn state(sync: SyncState, losing: u32) -> SavingState {
    SavingState {
        generation: 0,
        unsaved: false,
        saves: 1,
        unsent: 0,
        losing,
        sync,
    }
}

/// Letters synced each within a moment change nothing `saving` tells, the count of what is on its
/// way neither; one the server is slow to take is told once it has gone on for a moment, and that
/// it is through at once. What this device has yet to save is told at once, sync or no sync.
#[test]
fn a_sync_is_told_of_once_it_has_gone_on_for_a_moment() {
    let syncing = Syncing::default();
    let saved = state(SyncState::Saved, 0);
    let under_way = state(SyncState::Syncing, 1);
    let at = Duration::from_millis;

    for letter in 0..20 {
        let began = at(letter * 100);
        assert_eq!(
            syncing.told(under_way.clone(), Some(&saved), began),
            (saved.clone(), Some(began + SYNCING_AFTER))
        );
        assert_eq!(
            syncing.told(saved.clone(), Some(&saved), began + at(8)),
            (saved.clone(), None)
        );
    }

    let began = at(10_000);
    let due = began + SYNCING_AFTER;
    syncing.told(under_way.clone(), Some(&saved), began);
    assert_eq!(
        syncing.told(under_way.clone(), Some(&saved), due - at(1)),
        (saved.clone(), Some(due))
    );
    assert_eq!(
        syncing.told(under_way.clone(), Some(&saved), due),
        (under_way.clone(), None)
    );
    assert_eq!(
        syncing.told(saved.clone(), Some(&under_way), due + at(1)),
        (saved.clone(), None)
    );

    let unsaved = SavingState {
        unsaved: true,
        ..under_way
    };
    let (told, _) = syncing.told(unsaved, Some(&saved), at(20_000));
    assert_eq!((told.unsaved, told.losing), (true, 1));

    // Back from being offline, what waited is syncing at once.
    let offline = state(SyncState::Offline(3), 3);
    let back = state(SyncState::Syncing, 3);
    assert_eq!(
        syncing.told(back.clone(), Some(&offline), at(30_000)),
        (back, None)
    );
}
