use super::*;
use crate::database::short_id;

/// People write short ids down, so a row goes by the same one in every later build.
#[test]
fn a_short_id_is_made_as_it_always_was() {
    let row = Uuid::from_u128(0x0123456789ab7cde8f0123452129d0e9);
    assert_eq!(short_id("BE", row), "BE-GJKM79");
    let alphabet: String = (0..32)
        .map(|digit| short_id("", Uuid::from_u128(digit)).split_off(5))
        .collect();
    assert_eq!(alphabet, "0123456789ABCDEFGHJKMNPQRSTVWXYZ");
}
