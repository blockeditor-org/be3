use super::*;

#[test]
fn words_match_a_blocks_name_or_a_folder_above_it() {
    let mut names = table();
    put(&mut names, 1, None, "Team");
    put(&mut names, 2, Some(1), "Coast trip");
    put(&mut names, 3, Some(2), "Budget 2026");
    put(&mut names, 4, Some(1), "City trip");
    put(&mut names, 5, Some(4), "Budget 2026");
    let coast = "Team/Coast trip/Budget 2026";
    assert_eq!(found(&names, "budget coast"), [coast]);
    assert_eq!(found(&names, "COAST bud"), [coast], "in any order and case");
    assert_eq!(found(&names, "team coast budget"), [coast]);
    assert_eq!(
        found(&names, "coast"),
        ["Team/Coast trip", coast],
        "a folder, then what is in it"
    );
    assert!(found(&names, "budget sea").is_empty());
    assert!(
        found(&names, "udget").is_empty(),
        "words match from their start"
    );
    assert!(found(&names, " ").is_empty());
}
