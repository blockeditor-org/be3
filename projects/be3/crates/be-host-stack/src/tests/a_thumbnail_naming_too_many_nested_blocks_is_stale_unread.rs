use super::*;

/// A thumbnail's header is anyone's who may edit its block to write: one naming more nested
/// blocks than `MAX_NESTED` is not current, and none of them is read, so no reader pays a read
/// of each block's head per tile. One within it is current while each nested block's content
/// is still what it names.
#[test]
fn a_thumbnail_naming_too_many_nested_blocks_is_stale_unread() {
    let source = b"its content".to_vec();
    let header = |count: usize| be_block::ThumbnailHeader {
        source: source.clone(),
        nested: (0..count)
            .map(|_| be_block::NestedSource {
                block: Uuid::new_v4(),
                source: Some(b"nested".to_vec()),
            })
            .collect(),
        app: "be3.canvas".to_owned(),
        light: false,
        width: 2,
        height: 1,
    };
    let runtime = runtime();
    let reads = std::cell::Cell::new(0);
    let current = |header: &be_block::ThumbnailHeader, nested: &'static [u8]| {
        runtime.block_on(thumbnails::current(header, Some(&source), |_| {
            reads.set(reads.get() + 1);
            std::future::ready(Some(nested.to_vec()))
        }))
    };

    let within = header(thumbnails::MAX_NESTED);
    assert!(current(&within, b"nested"));
    assert_eq!(reads.get(), thumbnails::MAX_NESTED);
    assert!(
        !current(&within, b"changed"),
        "a nested block's content changed"
    );
    let mut labels = within.clone();
    for nested in &mut labels.nested {
        nested.source = None;
    }
    assert!(current(&labels, b"changed"), "its label says nothing of it");

    reads.set(0);
    assert!(!current(&header(thumbnails::MAX_NESTED + 1), b"nested"));
    assert!(!current(&header(15_000), b"nested"));
    assert_eq!(reads.get(), 0, "no nested block is read past the cap");
}
