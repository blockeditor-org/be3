use crate::{Pinned, new_files};

#[test]
fn only_what_a_list_newly_pins_is_new() {
    let file = |sha: char| Pinned {
        sha256: sha.to_string().repeat(64),
        size: 1,
        url: None,
        what: sha.to_string(),
    };
    let new = new_files(&[file('a'), file('b')], &[file('b'), file('c'), file('c')]);
    assert_eq!(new, vec![file('c')]);
}
