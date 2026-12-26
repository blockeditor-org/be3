use super::*;

#[test]
fn a_library_is_hashed_once_and_known_by_its_checksum_from_then_on() {
    let directory = std::env::temp_dir().join(format!("library-checks-{}", std::process::id()));
    let library = b"a library";
    let identity = be_wasm_dylink::identity(library);
    let check = |bytes: &[u8]| cache::check_library_in(&directory, bytes, &identity);
    let known = directory.join(format!("{identity}.library"));

    check(b"a damaged library").unwrap_err();
    assert!(!known.exists(), "a refused one is not remembered");
    check(library).unwrap();
    assert_eq!(
        cache::read(&known).unwrap(),
        cache::checksum(library).as_bytes()
    );
    check(b"a damaged library").unwrap_err();

    // Its checksum alone is asked: were it hashed again, this would be refused.
    cache::write(&known, cache::checksum(b"another").as_bytes()).unwrap();
    check(b"another").unwrap();
    check(library).unwrap();
    assert_eq!(
        cache::read(&known).unwrap(),
        cache::checksum(library).as_bytes()
    );

    let whole = std::fs::read(&known).unwrap();
    for damaged in [&whole[..whole.len() - 1], b"garbled"] {
        std::fs::write(&known, damaged).unwrap();
        check(b"a damaged library").unwrap_err();
        check(library).unwrap();
        assert_eq!(std::fs::read(&known).unwrap(), whole, "it is kept again");
    }
    std::fs::remove_dir_all(directory).unwrap();
}
