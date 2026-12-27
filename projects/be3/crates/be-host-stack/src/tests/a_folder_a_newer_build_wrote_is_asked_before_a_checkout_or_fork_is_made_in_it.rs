use super::*;
use be_block_graph::BlockParent;
use be_block_model::{BlockRef, Document, List, Model};
use be_sdk_api::VersionCommand;

/// A folder as a newer build writes it, with a block listed where this one does not read it.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerFolder {
    entries: List<be_type_workspace::FolderEntry>,
    #[schema(critical)]
    pinned: Option<BlockRef>,
}

impl be_block_content::Root for NewerFolder {
    const CONTENT_TYPE: Uuid = be_type_workspace::FolderContent::CONTENT_TYPE;
}

fn roots_of(content_type: Uuid) -> usize {
    with_shared(|shared| {
        let roots = shared.graph.query(super::graph::Query::Roots);
        roots
            .iter()
            .filter(|node| node.content_type == content_type)
            .count()
    })
    .unwrap_or_default()
}

fn refused_for(repository: Uuid, why: &str) {
    wait_until(why, |shared| {
        let status = version_status(shared, repository);
        status
            .filter(|status| !status.busy)
            .and_then(|status| status.error.as_ref())
            .is_some_and(|error| error.starts_with(why))
    });
}

/// What version control makes beside a block is listed by the folder that holds it. One that takes
/// no change, as a newer build wrote it, says so before anything is made or moved.
#[test]
fn a_folder_a_newer_build_wrote_is_asked_before_a_checkout_or_fork_is_made_in_it() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (newer, note, unused) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let content = Document::new(&NewerFolder {
        pinned: Some(BlockRef(note)),
        ..NewerFolder::default()
    });
    ask_for(vec![Query::Roots, Query::Subtree(newer)]);
    create(
        newer,
        be_type_workspace::FolderContent::CONTENT_TYPE,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Newer folder"),
        Some(be_lib_parts::WrittenContent::whole(content.to_bytes())),
        false,
    );
    create(
        note,
        be_type_text::TextContent::CONTENT_TYPE,
        BlockParent::Block(newer),
        be_block_content::BlockMetadata::named("Note"),
        Some(be_type_text::TextBlock::of("hello\n").written()),
        false,
    );
    create(
        unused,
        be_block_repository::RepositoryContent::CONTENT_TYPE,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("More history"),
        Some(be_block_repository::RepositoryContent::default().written()),
        false,
    );
    show_version(unused, be_block_repository::RepositoryContent::CONTENT_TYPE);
    set_parent(versioned.repository, BlockParent::Block(newer));
    flush_and_send();

    let held = with_shared(|shared| shared.graph.subtree(newer).len());
    let checkouts = roots_of(be_block_repository::CheckoutContent::CONTENT_TYPE);
    let adopt = VersionCommand::Adopt {
        block_id: note.into_bytes(),
    };
    let new_checkout = VersionCommand::NewCheckout {
        branch: be_block_repository::MAIN_BRANCH.to_owned(),
    };
    for (repository, command) in [
        (unused, adopt),
        (versioned.repository, VersionCommand::Fork),
        (versioned.repository, new_checkout),
    ] {
        // Refused for something else, so that what the last command was refused for is gone.
        version(
            repository,
            VersionCommand::CreateBranch {
                name: String::new(),
            },
        );
        refused_for(repository, "A branch needs a name.");
        version(repository, command);
        refused_for(repository, "A newer version of be-host changed that place.");
        flush_and_send();
        assert_eq!(
            with_shared(|shared| shared.graph.subtree(newer).len()),
            held,
            "nothing was made in the folder"
        );
        assert_eq!(
            roots_of(be_block_repository::CheckoutContent::CONTENT_TYPE),
            checkouts
        );
        let parent = node(note).and_then(|node| node.parent);
        assert_eq!(parent, Some(BlockParent::Block(newer)));
    }
}
