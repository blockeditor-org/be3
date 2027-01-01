use super::*;

#[test]
fn a_find_says_whether_more_match_than_it_answers() {
    let mut names = table();
    put(&mut names, 1, None, "Budget");
    for id in 2..=FOUND as u128 {
        put(&mut names, id, Some(1), "Note");
    }
    let answers = |names: &Names| {
        let found = names.find(&search("budget", &[], FOUND), |_| None);
        (found.blocks.len(), found.more)
    };
    assert_eq!(answers(&names), (FOUND, false), "all there are");
    put(&mut names, 1_000, Some(1), "Note");
    assert_eq!(answers(&names), (FOUND, true), "one more lies in it");
    for id in 2_000..2_000 + FOUND as u128 {
        put(&mut names, id, None, "Budget");
    }
    assert_eq!(answers(&names), (FOUND, true), "more are named so");
}
