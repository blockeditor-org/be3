use super::*;

/// The id of a block made `at` that many milliseconds.
fn made(at: u64) -> Uuid {
    uuid::Builder::from_unix_timestamp_millis(at, &[0; 10]).into_uuid()
}

#[test]
fn a_search_without_words_lists_the_newest_and_the_kinds_there_are() {
    let mut names = table();
    let (picture, unknown) = (Uuid::from_u128(8), Uuid::from_u128(9));
    names.types.insert(picture, "Picture".to_owned());
    let [oldest, deleted, middle, newest] = [1, 2, 3, 4].map(made);
    let folder = Uuid::max();
    for (kind, block, parent) in [
        (NOTE, folder, None),
        (NOTE, middle, Some(folder)),
        (NOTE, oldest, None),
        (NOTE, newest, None),
        (picture, deleted, None),
        (unknown, made(5), None),
    ] {
        let name = format!("{}", block.as_u64_pair().0 >> 16);
        let parent = parent.map(|parent: Uuid| parent.as_u128());
        put_of(&mut names, kind, block.as_u128(), parent, &name);
    }
    let held = |block: Uuid| (block == deleted).then_some(false);
    let listed = |names: &Names, types: &[Uuid], most: usize| {
        let found = names.find(&search("", types, most), held);
        let blocks: Vec<Uuid> = found.blocks.iter().map(|block| block.block_id).collect();
        (blocks, found.more)
    };

    let all = vec![newest, middle, oldest, folder];
    assert_eq!(listed(&names, &[NOTE], 4), (all, false));
    assert_eq!(listed(&names, &[NOTE], 2), (vec![newest, middle], true));
    assert_eq!(listed(&names, &[picture], 4), (Vec::new(), false));
    assert_eq!(names.kinds(held), [NOTE], "none of a deleted block alone");
    assert_eq!(names.kinds(|_| None), [NOTE, picture]);

    names.opened([oldest].into_iter());
    let last = vec![oldest, newest];
    assert_eq!(
        listed(&names, &[], 2),
        (last, true),
        "of any kind what was opened last comes first"
    );
    assert_eq!(
        listed(&names, &[NOTE], 2),
        (vec![newest, middle], true),
        "of one the newest does"
    );
}
