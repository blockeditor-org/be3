use super::*;

/// Frozen: a build tells by these bytes that the other end is of another build, and takes anything
/// else for a connection that failed. If this fails the change is wrong, not the test.
#[test]
fn the_greeting_keeps_the_bytes_every_build_reads_the_other_by() {
    let recorded = b"be3 hello\nbuild-7\0";
    assert!(hello("build-7", &()).starts_with(recorded));

    let later = [recorded, &b"what only a later build says"[..]].concat();
    assert_eq!(read_hello(&later).unwrap().build, "build-7");
    assert!(read_hello(b"HTTP/1.1 502 Bad Gateway").is_none());
}
