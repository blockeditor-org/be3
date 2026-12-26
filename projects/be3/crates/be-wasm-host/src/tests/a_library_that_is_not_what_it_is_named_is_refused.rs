use super::*;

#[test]
fn a_library_that_is_not_what_it_is_named_is_refused() {
    let Err(error) = host().load_bytes_with_libraries(&linked_app(), |_| Ok(b"another".to_vec()))
    else {
        panic!("a library whose SHA-256 is not its name was linked");
    };
    assert!(error.contains("its SHA-256 is"), "{error}");
}
