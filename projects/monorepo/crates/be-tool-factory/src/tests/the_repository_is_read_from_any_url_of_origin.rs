use super::*;

#[test]
fn the_repository_is_read_from_any_url_of_origin() {
    for url in [
        "https://github.com/o/r",
        "https://github.com/o/r.git",
        "git@github.com:o/r.git",
        "http://proxy@127.0.0.1:99/git/o/r",
    ] {
        assert_eq!(Gh::of(url).unwrap().url(), "https://github.com/o/r");
    }
    assert_eq!(
        github::run_and_job("https://github.com/o/r/actions/runs/12/job/34"),
        Some((12, 34))
    );
}
