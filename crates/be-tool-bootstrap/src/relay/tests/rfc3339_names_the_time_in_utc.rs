use super::*;

#[test]
fn rfc3339_names_the_time_in_utc() {
    let time = std::time::UNIX_EPOCH + Duration::from_secs(1_765_432_100);
    assert_eq!(super::super::rfc3339(time), "2025-12-11T05:48:20Z");
    assert_eq!(
        super::super::rfc3339(std::time::UNIX_EPOCH),
        "1970-01-01T00:00:00Z"
    );
}
