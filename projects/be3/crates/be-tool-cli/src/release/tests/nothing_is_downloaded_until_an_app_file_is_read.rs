use super::*;

/// Serving a release downloads nothing: discovery asks it for `build-info.json` as it starts,
/// which `be` has beside it, so a command that needs no block type (help, whoami) fetches
/// nothing, and the first file read fetches the list and that file alone.
#[test]
fn nothing_is_downloaded_until_an_app_file_is_read() {
    let app: &[u8] = b"the counter";
    let types: &[u8] = b"the counter's type module";
    let files = [("counter.wasm", app), ("counter_types.wasm", types)];
    let fake = Fake::new(&files, &files);
    let release = fake.release(cache());
    assert!(release.read(be_lib_build_id::FILE).is_err());
    assert_eq!(fake.fetches_of(HASHES), 0, "nothing was downloaded");

    assert_eq!(release.read("counter_types.wasm").as_deref(), Ok(types));
    assert_eq!(fake.fetches_of(HASHES), 1);
    assert_eq!(fake.fetches_of("counter.wasm"), 0, "only the file read");
}
