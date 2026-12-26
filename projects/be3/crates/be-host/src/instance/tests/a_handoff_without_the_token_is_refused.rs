use super::*;

#[test]
fn a_handoff_without_the_token_is_refused() {
    assert_eq!(parse(&request("secret"), "secret"), Ok(()));
    assert!(parse(&request("guess"), "secret").is_err());
    assert!(parse("secret quit", "secret").is_err());
    assert!(parse("secret show everything", "secret").is_err());
}
