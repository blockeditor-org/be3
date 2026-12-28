use super::*;

#[test]
fn a_descent_is_told_though_nothing_behind_the_ancestor_opens() {
    const OTHER_KEY: Uuid = Uuid::from_u128(0x6b66);
    let objects = MemoryStore::new();
    let with_keys = |held: &[Uuid]| {
        let keys = Keyring::new();
        for key in held {
            keys.insert(*key, ContentKey::from_bytes([9; 32]), Uuid::nil());
        }
        CommitStore::new(Vault::new(objects.clone(), keys))
    };
    let all = with_keys(&[KEY, OTHER_KEY]);
    let text: &[u8] = b"a";
    let locked = all.write(OTHER_KEY, CONTENT, text, AUTHOR, 1_000, None, Vec::new());
    let locked = locked.unwrap();
    let ancestor = commit(&all, "b", 2_000, Some(locked));
    let middle = commit(&all, "c", 3_000, Some(ancestor));
    let middle = commit(&all, "d", 4_000, Some(middle));
    let descendant = commit(&all, "e", 5_000, Some(middle));

    let store = with_keys(&[KEY]);
    assert!(store.try_get(locked).is_err());
    assert_eq!(
        store.is_ancestor(ancestor, descendant).unwrap(),
        Descent::Yes
    );
}
