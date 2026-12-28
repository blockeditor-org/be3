use super::*;

/// What signs these keeps the signature alone, so the bytes made again have to be the same ones.
#[test]
fn a_statement_its_verifier_makes_again_is_the_bytes_it_was_before() {
    let organization = [1; 16];
    let block = [2; 16];
    for (statement, before) in [
        (
            Statement::Escrow {
                organization,
                previous: [3; 16],
                maker: [4; 16],
                id: [5; 16],
                epoch: 6,
                public: [7; 32],
                head: [8; 32],
            },
            "1890388e17100101010101010101010101010101010127100303030303030303030303030303030337100404040404040404040404040404040447100505050505050505050505050505050551066720070707070707070707070707070707070707070707070707070707070707070777200808080808080808080808080808080808080808080808080808080808080808",
        ),
        (
            Statement::LogEntry {
                organization,
                block,
                id: [3; 16],
                said: [4; 32],
            },
            "185a485817100101010101010101010101010101010127100202020202020202020202020202020237100303030303030303030303030303030347200404040404040404040404040404040404040404040404040404040404040404",
        ),
        (
            Statement::LogHead {
                organization,
                block,
                size: 300,
                root: [3; 32],
            },
            "184b5849171001010101010101010101010101010101271002020202020202020202020202020202322c0147200303030303030303030303030303030303030303030303030303030303030303",
        ),
    ] {
        let encoded = be_wasm_schema::encode(&statement).unwrap();
        assert_eq!(hex::encode(encoded), before);
    }
}
