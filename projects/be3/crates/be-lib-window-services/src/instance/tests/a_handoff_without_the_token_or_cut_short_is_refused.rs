use super::*;

#[test]
fn a_handoff_without_the_token_or_cut_short_is_refused() {
    let with = vec![OpenedWith::Link("https://example.com/".to_owned())];
    let whole = request("secret", &with).expect("it says");
    assert_eq!(read(&*whole, "secret"), Ok(with.clone()));
    assert!(read(&*request("guess", &with).expect("it says"), "secret").is_err());
    assert!(read(&whole[..whole.len() - 1], "secret").is_err());
    assert!(read(&b"secret 2\nX\0"[..], "secret").is_err());
    assert!(read(&b"secret\n"[..], "secret").is_err());
    let two = vec![OpenedWith::Link(
        "https://example.com/\0Lhttps://example.com/2".to_owned(),
    )];
    assert!(request("secret", &two).is_err());
}
