use super::*;

fn arguments(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn options_name_the_tests_and_how_many_runs_at_once() {
    assert_eq!(
        options(arguments(&["a_test"]), 8),
        Ok(Options {
            name: "a_test".to_owned(),
            repeat: REPEAT,
            parallel: 8,
            limit: LIMIT,
            apart: false,
            group: None,
            latency: None,
            seeds: None,
            sim: false,
        })
    );
    let options = options(
        arguments(&[
            "a_test",
            "--repeat",
            "200",
            "--parallel",
            "14",
            "--limit",
            "60",
        ]),
        8,
    )
    .expect("the flags are known");
    assert_eq!(
        (options.repeat, options.parallel, options.limit),
        (200, 14, Duration::from_secs(60))
    );
    assert!(
        super::options(arguments(&["a", "--apart"]), 8)
            .expect("--apart is known")
            .apart
    );
    let grouped = super::options(arguments(&["--group", "shared-text-5"]), 8)
        .expect("--group is known and names the run");
    assert_eq!(
        (grouped.group.as_deref(), grouped.name.as_str()),
        (Some("shared-text-5"), "shared-text-5")
    );
    assert!(super::options(arguments(&["a", "--group", "shared-text-5"]), 8).is_err());
    assert!(super::options(arguments(&["--group", "text"]), 8).is_err());
    assert_eq!(
        super::options(arguments(&["a", "--latency", "100"]), 8)
            .expect("--latency is known")
            .latency,
        Some(Duration::from_millis(100))
    );
    let seeded = super::options(arguments(&["a", "--seeds", "30"]), 8).expect("--seeds is known");
    assert_eq!(
        (seeded.seeds, seeded.repeat),
        (Some(30), 30),
        "one run under each seed"
    );
    assert!(super::options(arguments(&["a", "--seeds", "3", "--apart"]), 8).is_err());
    assert!(
        super::options(arguments(&[]), 8).is_err(),
        "a name is needed"
    );
    assert!(
        super::options(arguments(&["a", "b"]), 8).is_err(),
        "and only one"
    );
    assert!(super::options(arguments(&["a", "--repeat", "0"]), 8).is_err());
    assert!(super::options(arguments(&["a", "--repeat"]), 8).is_err());
    assert!(super::options(arguments(&["a", "--forever"]), 8).is_err());
}
