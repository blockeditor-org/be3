use super::*;

/// The type of the blocks made here, which an app's editor shows.
const NOTE: Uuid = Uuid::from_u128(7);

/// The most a find answers here.
const FOUND: usize = 50;

/// A table with no server behind it, whose blocks are numbered.
fn table() -> Names {
    Names {
        types: HashMap::from([(NOTE, "Note".to_owned())]),
        ..Names::default()
    }
}

/// Puts block `id`, named `name`, in `parent`, or at the top.
fn put(names: &mut Names, id: u128, parent: Option<u128>, name: &str) {
    put_of(names, NOTE, id, parent, name);
}

/// Puts one of the type `kind`, as `put` does.
fn put_of(names: &mut Names, kind: Uuid, id: u128, parent: Option<u128>, name: &str) {
    put_changed(names, kind, (id, 0), parent, name);
}

/// Puts one last changed at `changed`, as `put_of` does.
fn put_changed(
    names: &mut Names,
    kind: Uuid,
    (id, changed): (u128, u64),
    parent: Option<u128>,
    name: &str,
) {
    let summary = BlockSummary {
        id: Uuid::from_u128(id),
        content_type: kind,
        access: be_block_graph::Access::View,
        author: None,
        parent: Some(parent.map_or(BlockParent::Root, |parent| {
            BlockParent::Block(Uuid::from_u128(parent))
        })),
        head: None,
        metadata: Vec::new(),
        version: None,
        key: None,
        scope: None,
        changed,
        entry: None,
        held: true,
        unplaced: None,
        opens_inside: false,
        sets_access: false,
        owner_only: false,
        size: 0,
        tree_size: 0,
    };
    names.put(&summary, Some(name.to_owned()));
}

fn search(text: &str, types: &[Uuid], most: usize) -> Search {
    Search {
        text: text.to_owned(),
        types: types.to_vec(),
        most: most as u32,
        ..Search::default()
    }
}

/// What a find for `text` answers, each as its path.
fn found(names: &Names, text: &str) -> Vec<String> {
    names
        .find(&search(text, &[], FOUND), |_| None)
        .blocks
        .into_iter()
        .map(|block| [block.folders, vec![block.name]].concat().join("/"))
        .collect()
}

/// How many rows and words a find for `text` looks at.
fn looked(names: &Names, text: &str) -> usize {
    names.looked.set(0);
    names.find(&search(text, &[], FOUND), |_| None);
    names.looked.get()
}

mod a_find_looks_at_what_matches_and_not_the_table;
mod a_find_says_whether_more_match_than_it_answers;
mod a_folder_renamed_or_moved_changes_the_path_of_what_is_in_it;
mod a_search_is_answered_again_only_once_what_it_reads_changed;
mod a_search_of_some_types_finds_their_blocks_alone;
mod a_search_without_words_lists_the_newest_and_the_kinds_there_are;
mod blocks_no_app_shows_take_no_place_of_those_one_does;
mod matches_as_good_as_each_other_come_in_one_order_whatever_their_ids;
mod the_best_matches_come_first;
mod words_match_a_blocks_name_or_a_folder_above_it;
