use super::*;

#[test]
fn a_request_answers_its_status_headers_and_body_up_to_its_limit() {
    let answered = fetched(request(answer_once(200), 1024)).expect("the request is answered");
    assert_eq!(answered.status, 200);
    assert_eq!(
        answered.body, b"granted",
        "the server heard the request's header"
    );
    assert!(
        answered
            .headers
            .iter()
            .any(|header| header.name.eq_ignore_ascii_case("x-answer") && header.value == "yes"),
        "the answer's headers come back: {:?}",
        answered.headers
    );

    let refused = fetched(request(answer_once(403), 1024)).expect("a refusal is an answer");
    assert_eq!(
        (refused.status, refused.body),
        (403, b"granted".to_vec()),
        "a refusal is answered with its status and body, not failed"
    );

    assert_eq!(
        fetched(request(answer_once(200), 3)).map(|answered| answered.status),
        Err(Failure::TooLarge),
        "a body past the limit is not read"
    );
    assert_eq!(
        fetched(request(answer_once(403), 3)).map(|answered| answered.status),
        Err(Failure::TooLarge),
        "nor a refusal's"
    );
}
