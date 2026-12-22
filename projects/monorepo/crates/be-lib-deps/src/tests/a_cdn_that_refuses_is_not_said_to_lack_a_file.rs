use super::*;

/// Only a 404 says a file is missing: any other error fails the command, which uploads nothing.
#[test]
fn a_cdn_that_refuses_is_not_said_to_lack_a_file() {
    let stand = Stand::start("erring", vec![(pinned("one", "first").sha256, 403)]);
    let pins = [stand.pin("one", "first"), stand.pin("two", "second")];

    for check in [true, false] {
        let error = stand
            .cdn()
            .audit(&stand.checkout, &pins, check)
            .unwrap_err();
        assert!(
            error.contains("did not answer for 1 of the 2 files asked about"),
            "{error}"
        );
    }
    assert!(stand.held.lock().unwrap().is_empty());
}
