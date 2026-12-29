use super::*;
use crate::transfer::{SavedBlock, decode, encode};

/// A block file as a later version may write it.
#[derive(be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct LaterFile {
    blocks: Vec<SavedBlock>,
    made: u64,
    #[schema(critical)]
    locked: bool,
}

#[test]
fn a_block_file_reads_back_whole_and_says_why_when_it_does_not() {
    let [top, inside, elsewhere, author] = [1, 2, 3, 4].map(Uuid::from_u128);
    let entry = |said| crate::ExportedEntry {
        organization: elsewhere,
        block: inside,
        seq: 1 << 40,
        id: Uuid::from_u128(5),
        author,
        arrival: -7,
        said,
        signature: vec![9; 64],
        rest: be_wasm_schema::Unknown::default(),
    };
    let said = crate::Said {
        salt: [3; crate::LOG_SALT_BYTES],
        bytes: b"hello".to_vec(),
    };
    let block = |id, parent, content| SavedBlock {
        id,
        block_type: be_type_workspace::WorkspaceContent::CONTENT_TYPE,
        parent,
        metadata: be_block_content::BlockMetadata::named("Notes"),
        references: vec![elsewhere],
        content,
        log: Vec::new(),
    };
    let blocks = vec![
        block(top, None, None),
        SavedBlock {
            log: vec![entry(Some(said)), entry(None)],
            ..block(inside, Some(0), Some(vec![7; 70_000]))
        },
        block(elsewhere, Some(1), Some(Vec::new())),
    ];
    let file = encode(blocks.clone());
    assert_eq!(decode(&file), Ok(blocks.clone()));

    let refused = |bytes: &[u8]| decode(bytes).expect_err("it does not read");
    assert_eq!(refused(b"%PDF-1.7"), "this is not a block file");
    let magic = b"be3 block file\n";
    assert!(file.starts_with(magic));
    for broken in [magic, &file[..file.len() - 1], &[&file[..], b"!"].concat()] {
        assert_eq!(refused(broken), "this block file is damaged");
    }
    let moved = |change: fn(&mut Vec<SavedBlock>)| {
        let mut blocks = blocks.clone();
        change(&mut blocks);
        refused(&encode(blocks))
    };
    let alone = "a block file holds one block and what is inside it";
    assert_eq!(moved(Vec::clear), alone);
    assert_eq!(moved(|blocks| blocks[2].parent = None), alone);
    let before = "a block in the file comes before its parent";
    assert_eq!(moved(|blocks| blocks[1].parent = Some(1)), before);
    assert_eq!(moved(|blocks| blocks[0].parent = Some(0)), before);
    assert_eq!(
        moved(|blocks| blocks[2].id = blocks[0].id),
        "the block file holds one block twice"
    );

    // What a later version adds is read past, unless it says it may not be.
    let later = |locked| {
        let file = LaterFile {
            blocks: blocks.clone(),
            made: 5,
            locked,
        };
        [&magic[..], &be_wasm_schema::encode(&file).unwrap()].concat()
    };
    assert_eq!(decode(&later(false)), Ok(blocks.clone()));
    assert_eq!(
        refused(&later(true)),
        "another version made this block file, and this one can't read it"
    );
}
