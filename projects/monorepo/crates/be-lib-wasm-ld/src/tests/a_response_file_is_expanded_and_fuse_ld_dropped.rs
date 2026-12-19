#[test]
fn a_response_file_is_expanded_and_fuse_ld_dropped() {
    let path = std::env::temp_dir().join(format!("wasm-ld-{}.args", std::process::id()));
    std::fs::write(&path, "-fuse-ld=lld \"a b\" -o out\n").unwrap();
    let arguments = crate::expand(vec!["--first".into(), format!("@{}", path.display())]).unwrap();
    assert_eq!(
        crate::for_lld(arguments),
        ["--first", "a b", "-o", "out"].map(str::to_owned)
    );
    std::fs::remove_file(path).unwrap();
}
