use crate::relay::hash_of;

/// The version is said to whoever asks on this machine, and the proxy's URL may hold a password.
#[test]
fn another_environment_is_another_version() {
    let hash = |values: [&str; 2]| hash_of(&values.map(str::to_owned));
    let one = hash(["http://user:secret@proxy", ""]);
    assert_eq!(one, hash(["http://user:secret@proxy", ""]));
    assert_ne!(one, hash(["http://user:other@proxy", ""]));
    assert_ne!(one, hash(["", "http://user:secret@proxy"]));
    assert!(one.len() == 16 && one.bytes().all(|byte| byte.is_ascii_hexdigit()));
}
