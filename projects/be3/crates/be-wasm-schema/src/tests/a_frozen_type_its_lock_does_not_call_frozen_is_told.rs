use super::*;

#[test]
#[should_panic(expected = "schema.lock does not say from which id on")]
fn a_frozen_type_its_lock_does_not_call_frozen_is_told() {
    crate::frozen::check::<FrozenPoint>(false, None);
}
