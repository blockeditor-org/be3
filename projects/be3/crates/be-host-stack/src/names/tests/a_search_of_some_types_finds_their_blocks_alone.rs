use super::*;

use be_sdk_api::BlockParent as Location;

/// What a search leaves out takes no place of what it finds.
#[test]
fn a_search_of_some_types_finds_their_blocks_alone() {
    let mut names = table();
    let (picture, folder) = (Uuid::from_u128(8), 1);
    names.types.insert(picture, "Picture".to_owned());
    put(&mut names, folder, None, "Beach");
    for note in 2..=2 * FOUND as u128 {
        put(&mut names, note, Some(folder), "Beach");
    }
    let ids = [1_000, 1_001, 1_002];
    let [dunes, sea, cliff] = ids.map(Uuid::from_u128);
    put_of(&mut names, picture, ids[0], Some(folder), "Dunes");
    put_of(&mut names, picture, ids[1], Some(2), "Sea");
    put_of(&mut names, picture, ids[2], Some(2), "Cliff");
    for text in ["beach", ""] {
        let found = |asked: Search| {
            let found = names.find(&asked, |_| None);
            let mut found: Vec<_> = found.blocks.iter().map(|found| found.block_id).collect();
            found.sort();
            found
        };
        let pictures = search(text, &[picture], FOUND);
        assert_eq!(found(pictures.clone()), [dunes, sea, cliff], "{text}");
        let elsewhere = Search {
            outside: Some(Location::Block(Uuid::from_u128(folder))),
            except: vec![cliff],
            ..pictures
        };
        assert_eq!(found(elsewhere), [sea], "{text}");
        let notes = Search {
            outside: Some(Location::Block(Uuid::from_u128(folder))),
            ..search(text, &[NOTE], 1)
        };
        assert_eq!(found(notes), [Uuid::from_u128(folder)], "{text}");
    }
}
