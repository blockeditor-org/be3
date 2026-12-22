use super::*;

#[test]
fn saving_the_same_document_twice_gives_the_same_parts() {
    let document = deck(3000);
    let parts = document.to_parts();
    assert_eq!(document.to_parts(), parts);
    assert_eq!(from_parts::<Deck>(&parts).to_parts(), parts);
    assert_eq!(
        Document::<Deck>::from_bytes(&document.to_bytes())
            .expect("the bytes decode")
            .to_parts(),
        parts
    );
}
