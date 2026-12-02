use uuid::Uuid;

use super::*;

/// The thumbnails a device keeps for itself stay within their room, those shown longest ago
/// going first, before a reopen too, and go with a block this account lost.
#[test]
fn local_thumbnails_keep_within_their_room_and_go_with_access() {
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let refs = RefsDb::open(&path).unwrap().scope(scope.clone()).unwrap();
    refs.limit_local_thumbnails(250);
    let [first, second, third] = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    let picture = |byte: u8| vec![byte; 99];
    refs.keep_local_thumbnail(first, vec![1], picture(1)).unwrap();
    refs.keep_local_thumbnail(second, vec![2], picture(2)).unwrap();
    assert_eq!(refs.local_thumbnail(second), Some((vec![2], picture(2))));
    // The first is shown again, so the second is the one shown longest ago once there is no
    // room for a third.
    assert_eq!(refs.local_thumbnail(first), Some((vec![1], picture(1))));
    refs.keep_local_thumbnail(third, vec![3], picture(3)).unwrap();
    assert_eq!(refs.local_thumbnail(second), None);
    assert!(refs.local_thumbnail(first).is_some());
    assert!(refs.local_thumbnail(third).is_some());
    // A newer picture of a block takes the place of its older one.
    refs.keep_local_thumbnail(third, vec![4], picture(4)).unwrap();
    assert_eq!(refs.local_thumbnail(third), Some((vec![4], picture(4))));

    // Kept before the third but shown after it, before a reopen, the first outlasts it once
    // room is needed after the reopen.
    assert!(refs.local_thumbnail(first).is_some());
    let reopened = RefsDb::open(&path).unwrap().scope(scope.clone()).unwrap();
    reopened.limit_local_thumbnails(250);
    assert_eq!(reopened.local_thumbnail(second), None);
    let fourth = Uuid::new_v4();
    reopened
        .keep_local_thumbnail(fourth, vec![5], picture(5))
        .unwrap();
    assert_eq!(reopened.local_thumbnail(third), None, "shown longest ago, it went");
    assert_eq!(reopened.local_thumbnail(first), Some((vec![1], picture(1))));
    reopened
        .keep_local_thumbnail(third, vec![4], picture(4))
        .unwrap();

    // A block this account lost takes its picture with it; one forgotten goes too.
    reopened.lose_access(first).unwrap();
    reopened.forget_local_thumbnail(third).unwrap();
    assert_eq!(reopened.local_thumbnail(first), None);
    assert_eq!(reopened.local_thumbnail(third), None);
    let again = RefsDb::open(&path).unwrap().scope(scope).unwrap();
    assert_eq!(again.local_thumbnail(first), None);
    assert_eq!(again.local_thumbnail(third), None);
    let _ = std::fs::remove_file(&path);
}
