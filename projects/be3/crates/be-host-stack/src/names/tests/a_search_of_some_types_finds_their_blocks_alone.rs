use super::*;

#[test]
fn a_search_of_some_types_finds_their_blocks_alone() {
    let mut names = table();
    let picture = Uuid::from_u128(8);
    names.types.insert(picture, "Picture".to_owned());
    for note in 1..=2 * FOUND as u128 {
        put(&mut names, note, None, "Beach");
    }
    put(&mut names, 1_000, Some(1), "Dunes");
    let row = names.rows.get_mut(&Uuid::from_u128(1_000));
    row.expect("it was put").content_type = picture;
    let pictures = names.find("beach", &[picture], |_| None);
    let pictures: Vec<_> = pictures.blocks.iter().map(|found| &*found.name).collect();
    assert_eq!(pictures, ["Dunes"]);
}
