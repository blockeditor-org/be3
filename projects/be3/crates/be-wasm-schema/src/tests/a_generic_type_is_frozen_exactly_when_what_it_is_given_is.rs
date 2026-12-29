use super::*;

#[derive(Schema)]
#[schema(frozen, gains_critical)]
struct Kept<K, V> {
    key: K,
    values: Vec<V>,
}

/// It holds what is not frozen all the same, as it is then not frozen itself.
#[test]
fn a_generic_type_is_frozen_exactly_when_what_it_is_given_is() {
    const {
        assert!(Kept::<u32, String>::FROZEN);
        assert!(!Kept::<u32, Nothing>::FROZEN);
        assert!(!Kept::<Nothing, u32>::FROZEN);
        assert!(!Kept::<u32, Kept<u32, Nothing>>::FROZEN);
        assert!(!Pair::<u32>::FROZEN);
    }
    let kept = Kept {
        key: 1u32,
        values: vec![Nothing],
    };
    assert_eq!(decode::<Kept<u32, Nothing>>(&bytes(&kept)).unwrap().key, 1);
}
