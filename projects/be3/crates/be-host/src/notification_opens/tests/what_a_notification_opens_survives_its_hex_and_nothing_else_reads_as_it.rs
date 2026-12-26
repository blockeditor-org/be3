use super::*;

#[test]
fn what_a_notification_opens_survives_its_hex_and_nothing_else_reads_as_it() {
    let opens: Vec<u8> = (0..=255).collect();
    assert_eq!(unhex(&hex(&opens)), Some(opens));
    assert_eq!(unhex(""), Some(Vec::new()));
    assert_eq!(unhex("abc"), None, "an odd length");
    assert_eq!(unhex("zz"), None, "no hex digits");
    assert_eq!(unhex("é0"), None, "a letter of two bytes");
}
