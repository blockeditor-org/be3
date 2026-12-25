use super::*;

#[test]
fn a_build_downloads_only_what_it_is_asked_for() {
    let build = |words: &str| {
        let arguments = words.split(' ').map(str::to_owned).collect();
        buck::downloading_only_what_is_asked(arguments).join(" ")
    };
    assert_eq!(build("build //a:b"), "build -M none //a:b");
    assert_eq!(
        build("build //a:b -- --show-output"),
        "build -M none //a:b -- --show-output"
    );
    for asked in [
        "build -M all //a:b",
        "build --materializations=all //a:b",
        "build //a:b --out file",
        "build //a:b --out=file",
        "build //a:b --show-output",
        "build //a:b --show-full-simple-output",
    ] {
        assert_eq!(build(asked), asked);
    }
}
