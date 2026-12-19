use super::*;

/// Under `--seeds`, each seed that failed is listed, in order, with the calls its rounds held
/// back, read from its log as a test holds them again; one that held nothing says so.
#[test]
fn a_seed_that_failed_is_reported_with_the_calls_it_held() {
    let directory = env::temp_dir().join(format!("stress-seeds-{}", std::process::id()));
    fs::create_dir_all(&directory).expect("the directory is made");
    let log = directory.join("4.log");
    fs::write(
        &log,
        format!(
            "panicked at a test\n{SIM_HELD}be3.stack be3:root/host#stack_start 2 1\nnoise\n{SIM_HELD}be3.triangle 0x7777 1 1\n"
        ),
    )
    .expect("the log is written");
    let held = held(&log);
    assert_eq!(
        held,
        [
            "be3.stack be3:root/host#stack_start 2 1",
            "be3.triangle 0x7777 1 1"
        ]
    );
    let failures = [
        Failure {
            reason: "a reason".to_owned(),
            log: log.clone(),
            seeded: Some((5, held)),
        },
        Failure {
            reason: "a reason".to_owned(),
            log: directory.join("2.log"),
            seeded: Some((3, Vec::new())),
        },
    ];
    assert_eq!(
        seeds_report(&failures),
        format!(
            "  seed 3 ({SIM_SEED}=3) held: nothing\n  seed 5 ({SIM_SEED}=5) held:\n    be3.stack be3:root/host#stack_start 2 1\n    be3.triangle 0x7777 1 1\n"
        )
    );
    let _ = fs::remove_dir_all(&directory);
}
