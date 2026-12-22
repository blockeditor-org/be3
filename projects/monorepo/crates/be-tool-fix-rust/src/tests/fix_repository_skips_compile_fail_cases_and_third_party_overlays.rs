use super::*;
use std::fs;

#[test]
fn fix_repository_skips_compile_fail_cases_and_third_party_overlays() {
    let root = temporary_directory();
    let source = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {}\n}\n";
    let left = [
        "projects/widget/compile_fail/widget/case.rs",
        "third-party/rust/overlays/widget/src/lib.rs",
    ]
    .map(|path| root.join(path));
    for path in &left {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }

    fix(&root, false).unwrap();

    for path in &left {
        assert_eq!(fs::read_to_string(path).unwrap(), source);
        assert_eq!(
            fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1,
            "nothing is split out of it"
        );
    }

    fs::remove_dir_all(root).unwrap();
}
