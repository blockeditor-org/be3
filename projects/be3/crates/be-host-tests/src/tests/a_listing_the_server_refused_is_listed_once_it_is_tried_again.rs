use super::*;
use be_block_protocol::{ErrorCode, Listing, Query};

/// Nothing asks by itself for a listing refused for good: a device that keeps nothing of it says
/// in the files why it is missing, with a button that has it asked for again.
#[test]
fn a_listing_the_server_refused_is_listed_once_it_is_tried_again() {
    let server = server();
    let mut host = HostTest::device(&server.account("Dev"));
    let deleted = |query: &Query| {
        matches!(
            query,
            Query::List {
                listing: Listing::Deleted,
                ..
            }
        )
    };
    server.refuse_reads(
        ErrorCode::InvalidRequest,
        Some(std::sync::Arc::new(deleted)),
    );
    start_adding_to_my_files(&mut host, "Text");
    host.type_text("Recipes");
    host.key("Enter");
    host.wait("TreeItem \"Recipes\"");
    let more = row_menu(&mut host, "Recipes");
    host.click(&more);
    host.click("MenuItem \"Delete\"");
    host.synced();

    let failed = "Couldn't load Recently Deleted";
    let again = "#file-tree.note.orphans.try-again";
    host.click("#file-tree.orphans.chevron");
    host.wait(failed);
    host.click(again);
    host.wait(failed);

    server.fail_reads(None);
    host.click(again);
    host.wait("TreeItem \"Recipes\"");
    assert!(!host.shown(again) && !host.shown(failed));
    host.close();
}
