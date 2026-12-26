use super::*;

#[test]
fn a_builders_own_builds_run_here_and_verify_does_not() {
    assert!(here::is_here("buck", true, true));
    assert!(here::is_here("test", true, true));
    for command in ["verify", "ci", "deploy", "buckify", "deps"] {
        assert!(!here::is_here(command, true, true), "{command}");
    }
    assert!(
        !here::is_here("test", false, true),
        "any other machine's, and CI's"
    );
    assert!(!here::is_here("test", true, false), "another platform's");

    let line = |words: &str| words.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(
        here::asking(&line("build -M none //a:b"), true),
        line("build -c monorepo.run_here=true -M none //a:b")
    );
    assert_eq!(
        here::asking(&line("build //a:b"), false),
        line("build //a:b")
    );
    assert_eq!(
        here::asking(&line("build -m release //a:b"), true),
        line(
            "build -c monorepo.run_here=true -c buck2.default_allow_cache_upload=false -m release //a:b"
        ),
        "a deploy's profile is not uploaded"
    );
    assert_eq!(
        here::asking(&line("log summary"), true),
        line("log summary")
    );
}
