use super::*;
use crate::database_view::ColumnRef;

/// A view keeps the columns it hides by this id, so another would hide one twice.
#[test]
fn an_inverse_column_goes_by_the_id_it_always_did() {
    let database = Uuid::from_u128(0x0123456789ab7cde8f0123452129d0e9);
    let field = Uuid::from_u128(0xfedcba98765443218fedcba987654321);
    let id = ColumnRef::inverse(database, field).id();
    assert_eq!(id, Uuid::from_u128(0x7413a9ce8fe95d23a009ff9f54c42466));
}
