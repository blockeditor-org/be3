use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use be_block_protocol::{ErrorCode, Listing, Query};

/// Nothing asks by itself for a listing refused for good, as a folder's is here once the device
/// connects again: the files say why it is missing, with a button that has it asked for again.
/// Sorted by size, the folder has its sizes asked for too.
#[test]
fn a_listing_the_server_refused_is_listed_once_it_is_tried_again() {
    let server = server();
    let mut host = HostTest::device(&server.account("Dev"));
    start_adding_folder_to_my_files(&mut host);
    host.key("Enter");
    host.gone("TextInput \"Name\" value=\"Folder\"");
    let menu = row_menu(&mut host, "Folder");
    host.click(&menu);
    host.click("#file-tree.more");
    host.click("#file-tree.add");
    choose_type(&mut host, "Text");
    host.wait("TextInput \"Name\" value=\"Text\" focused");
    host.key("Enter");
    host.wait("TreeItem \"Text\"");
    goes_into(&mut host, "Folder");
    host.click("#file-tree.order");
    host.click("#view.file-tree.sort.size");
    host.click("#dock.editors.back");
    host.wait("TreeItem \"My files\"");
    host.synced();

    let id = menu
        .rsplit_once("#file-tree.")
        .and_then(|(_, menu)| menu.strip_suffix(".more"));
    let folder: uuid::Uuid = id.and_then(|id| id.parse().ok()).expect("the folder's id");
    let refused = Arc::new(AtomicUsize::new(0));
    let refusing = Arc::clone(&refused);
    let within = move |query: &Query| {
        let refuses = matches!(
            query,
            Query::List { listing: Listing::References(listed), .. } if *listed == folder
        );
        refusing.fetch_add(usize::from(refuses), Ordering::Relaxed);
        refuses
    };
    server.refuse_reads(ErrorCode::InvalidRequest, Some(Arc::new(within)));
    server.cut();
    let failed = "Couldn't load what this block links to";
    let again = "#file-tree.files > #file-tree.note.2.try-again";
    host.wait(failed);

    // Slow enough that it is loading for a while first.
    server.slow(std::time::Duration::from_millis(200));
    let before = refused.load(Ordering::Relaxed);
    host.click(again);
    while refused.load(Ordering::Relaxed) == before {
        host.synced();
    }
    host.wait(failed);

    server.fail_reads(None);
    host.click(again);
    host.wait("TreeItem \"Text\"");
    assert!(!host.shown(again) && !host.shown(failed));
    host.close();
}
