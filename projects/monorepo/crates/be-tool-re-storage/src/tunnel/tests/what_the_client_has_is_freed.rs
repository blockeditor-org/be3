use super::*;

#[test]
fn what_the_client_has_is_freed() {
    let mut down = Down::default();
    for read in [&b"abc"[..], b"d", b"efgh"] {
        down.push(Bytes::copy_from_slice(read));
    }
    assert_eq!(down.length(), 8);
    let from = |down: &Down, position| down.from(position).to_vec();
    assert_eq!(
        [from(&down, 0), from(&down, 3), from(&down, 6)],
        [&b"abc"[..], b"d", b"gh"]
    );
    assert!(!down.forget(0) && !down.forget(9));
    assert!(down.forget(5));
    assert_eq!((down.length(), down.reads.len()), (3, 1));
    assert_eq!(from(&down, 5), b"fgh");
    assert!(down.forget(8) && !down.forget(8));
    assert_eq!((down.length(), down.reads.len()), (0, 0));
}
