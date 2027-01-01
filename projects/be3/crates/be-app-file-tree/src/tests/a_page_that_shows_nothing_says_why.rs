use be_sdk_beui::be_block_content::BlockContent;

use super::*;

#[test]
fn a_page_that_shows_nothing_says_why() {
    let folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "House move");
    let inside = BlockQuery::References(folder.id);

    let mut failed = page(folder.clone(), Vec::new());
    failed
        .host
        .fail_blocks(inside, "The server is down".to_owned());
    failed.settle();
    assert!(failed.says("Couldn't load this folder") && failed.says("The server is down"));
    assert!(!failed.says("Empty folder"));
    failed.test.snapshot("a_folder_that_did_not_load");
    let kept = named_block(5, PLAIN, folder.id, "Plan");
    failed.host.set_blocks(inside, vec![kept.clone()]);
    failed.settle();
    assert!(failed.test.shown(&format!("file-tree.{}.row", kept.id)));
    assert!(!failed.test.shown("file-tree.empty"));

    let mut barred = folder;
    barred.access = AccessLevel::None;
    let mut barred = page(barred, Vec::new());
    assert!(barred.says("You have no access to this folder") && !barred.says("Empty folder"));
    barred.test.snapshot("a_folder_one_has_no_access_to");
}
