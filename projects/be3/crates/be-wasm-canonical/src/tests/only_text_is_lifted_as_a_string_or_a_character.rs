use super::*;

#[test]
fn only_text_is_lifted_as_a_string_or_a_character() {
    let mut guest = Fake::new(64);
    guest.write(8, "ünï".as_bytes());
    assert_eq!(string(&mut guest, 8, 5), Ok("ünï".to_owned()));
    assert!(string(&mut guest, 8, 4).is_err(), "cut inside a character");
    assert_eq!(string(&mut guest, 8, 0), Ok(String::new()));
    assert_eq!(char(0x1f642), Ok('\u{1f642}'));
    assert!(char(0xd800).is_err(), "a surrogate");
    assert!(char(0x11_0000).is_err());
}
