use std::cell::RefCell;
use std::collections::BTreeMap;

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{List, Root, Space, Text};
use be_sdk_beui::{BlockInfo, BlockQuery, Editor, Loaded};

use super::*;
use crate::root::arrange::{Arrangements, Sort};
use crate::root::rows::{RowKey, Tree};

/// The rows whose keys are counted under `OUTLINE` in place of a row of their own.
const OUTLINE: &str = "outline";

thread_local! {
    static WOKEN: RefCell<BTreeMap<String, usize>> = const { RefCell::new(BTreeMap::new()) };
}

fn woke(what: String) {
    WOKEN.with_borrow_mut(|woken| *woken.entry(what).or_default() += 1);
}

/// The files pane's tree with a reader of each row and one of their places, each counted as it
/// runs.
#[component]
fn CountedTree(editor: Editor, sorted: bool) -> NodeId {
    let arrangements = Arrangements::new(editor);
    if sorted {
        arrangements.sort(MY_FILES, Sort::Name);
    }
    let tree = Tree::watch(editor, arrangements);
    let outline = tree.outline();
    create_effect(move || {
        outline.with(|_| ());
        woke(OUTLINE.to_owned());
    });
    let keys = create_memo(move || {
        outline.with(|rows| rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>())
    });
    view! {
        <List spacing=Space::None>
            <ForEach value={keys}>|key: RowKey| {
                let row = tree.row(key);
                create_effect(move || woke(row.get().map(|row| row.label).unwrap_or_default()));
                view! {
                    <Text>{""}</Text>
                }
            }</ForEach>
        </List>
    }
}

/// The rows of My files, the eighth named `renamed`.
fn rows(count: u128, renamed: &str) -> Vec<BlockInfo> {
    (0..count)
        .map(|index| {
            let name = match index {
                7 => renamed.to_owned(),
                _ => format!("Row {index:04}"),
            };
            named_block(100 + index, FOLDER, MY_FILES, &name)
        })
        .collect()
}

const FOLDER: Uuid = <FolderContent as be_sdk_beui::be_block_content::BlockContent>::CONTENT_TYPE;

/// What ran for `change`, by the label its row then shows.
fn ran(
    test: &mut BeuiTest<FileTreeRoot>,
    change: impl FnOnce(&EditorHost),
) -> Vec<(String, usize)> {
    WOKEN.with_borrow_mut(BTreeMap::clear);
    let host = test.host().clone();
    change(&host);
    test.run();
    WOKEN.take().into_iter().collect()
}

fn check(sorted: bool, count: u128) {
    let host = EditorHost::default();
    host.set_editable(true);
    let owner = OwnedEditor::new(host.clone(), Uuid::new_v4());
    let editor = *owner;
    let mut test = BeuiTest::<FileTreeRoot>::with_view(owner, move || {
        view! {
            <Root>
                <Loaded>
                    <CountedTree editor sorted />
                </Loaded>
            </Root>
        }
    });
    test.run();
    let listed = rows(count, "Row 0007");
    host.set_blocks(BlockQuery::Roots, vec![files_workspace(&host, &listed)]);
    test.run();
    host.set_blocks(BlockQuery::References(MY_FILES), listed);
    test.run();
    let one = |label: &str| vec![(label.to_owned(), 1)];

    let renamed = ran(&mut test, |host| {
        host.set_blocks(BlockQuery::References(MY_FILES), rows(count, "Row 0007b"));
    });
    assert_eq!(
        renamed,
        one("Row 0007b"),
        "a rename among {count}, sorted: {sorted}"
    );

    // Typing into the text grows it too, and My files, which holds it.
    let grown = ran(&mut test, |host| {
        let mut grown = rows(count, "Row 0007b");
        grown[7].tree_size = 100;
        host.set_blocks(BlockQuery::References(MY_FILES), grown);
    });
    assert_eq!(grown, one("Row 0007b"));
    let mut files = files_workspace(&host, &rows(count, ""));
    files.tree_size = 100;
    let held = ran(&mut test, |host| {
        host.set_blocks(BlockQuery::Roots, vec![files.clone()]);
    });
    assert_eq!(held, one("My files"));

    files.set_name("Our files");
    let section = ran(&mut test, |host| {
        host.set_blocks(BlockQuery::Roots, vec![files])
    });
    assert_eq!(
        section,
        one("Our files"),
        "a section's rename runs its row alone"
    );

    let moved = ran(&mut test, |host| {
        host.set_blocks(BlockQuery::References(MY_FILES), rows(count, "Zebra"));
    });
    let mut expected = one("Zebra");
    if sorted {
        expected.push((OUTLINE.to_owned(), 1));
    }
    assert_eq!(
        moved, expected,
        "only a new place among those sorted places the rows anew"
    );
}

#[test]
fn renaming_one_row_of_many_wakes_only_what_reads_that_row() {
    for sorted in [false, true] {
        for count in [50, 500] {
            check(sorted, count);
        }
    }
}
