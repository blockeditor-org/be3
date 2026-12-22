use super::*;

#[test]
fn mapping_references_replaces_each_in_place_and_nothing_else() {
    let linked = |by: u8| Linked {
        to: Reference([1 + by; 16]),
        many: vec![Reference([2 + by; 16]), Reference([3 + by; 16])],
        child: Some(Box::new(Linked {
            to: Reference([4 + by; 16]),
            many: Vec::new(),
            child: None,
        })),
    };
    let map = |Reference(id): Reference| Reference(id.map(|byte| byte + 10));
    let mapped = map_references(Wire::Message, &bytes(&linked(0)), map).unwrap();
    assert_eq!(mapped, bytes(&linked(10)));
    let alone = map_references(Wire::Reference, &bytes(&Reference([1; 16])), map).unwrap();
    assert_eq!(alone, bytes(&Reference([11; 16])));
}
