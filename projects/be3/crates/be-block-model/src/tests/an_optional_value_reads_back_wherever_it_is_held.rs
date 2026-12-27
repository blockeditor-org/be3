use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Choices {
    chosen: Option<u32>,
    owner: Option<uuid::Uuid>,
    unset: Option<u32>,
    votes: Map<u32, Option<u32>>,
    last: LatestMap<u32, Option<u32>>,
}

#[test]
fn an_optional_value_reads_back_wherever_it_is_held() {
    let choices = Choices {
        chosen: Some(0),
        owner: Some(uuid::Uuid::from_u128(7)),
        unset: None,
        votes: [(1, Some(0)), (2, None), (3, Some(300))]
            .into_iter()
            .collect(),
        last: LatestMap::default(),
    };
    let mut document = Document::new(&choices);
    assert_eq!(document.root(), choices);
    for (key, value) in [(1, Some(5)), (2, None)] {
        let stamp = document.root().last.next(&key, 1, uuid::Uuid::from_u128(9));
        document.apply(
            &Choices::LAST
                .put(ObjectId::ROOT, &key, Some(&value), stamp)
                .into(),
        );
    }
    let held = document.root();
    assert_eq!(held.last.get(&1), Some(&Some(5)));
    assert_eq!(held.last.get(&2), Some(&None));
    let saved = Document::<Choices>::from_bytes(&document.to_bytes()).expect("it loads");
    assert_eq!(saved.root(), held);
    assert_eq!(
        be_wasm_schema::encode(&held).expect("it encodes"),
        crate::read_stored(&document.to_bytes()).expect("the bytes read")
    );
}
