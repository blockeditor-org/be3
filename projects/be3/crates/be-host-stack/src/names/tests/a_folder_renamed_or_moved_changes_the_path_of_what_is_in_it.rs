use super::*;

#[test]
fn a_folder_renamed_or_moved_changes_the_path_of_what_is_in_it() {
    let mut names = table();
    put(&mut names, 1, None, "Home");
    put(&mut names, 2, None, "Work");
    put(&mut names, 3, Some(1), "Letters");
    put(&mut names, 4, Some(3), "Draft");
    put(&mut names, 3, Some(1), "Mail");
    assert_eq!(found(&names, "draft mail"), ["Home/Mail/Draft"]);
    assert!(found(&names, "draft letters").is_empty());
    put(&mut names, 3, Some(2), "Mail");
    assert_eq!(found(&names, "draft work"), ["Work/Mail/Draft"]);
    assert!(found(&names, "draft home").is_empty());
    let trashed = |block| (block == Uuid::from_u128(3)).then_some(false);
    assert!(
        names
            .find(&search("draft", &[], FOUND), trashed)
            .blocks
            .is_empty(),
        "a deleted folder takes what is in it along"
    );
    names.remove(Uuid::from_u128(3));
    assert!(
        found(&names, "draft").is_empty(),
        "and so does one out of this account's reach"
    );
}
