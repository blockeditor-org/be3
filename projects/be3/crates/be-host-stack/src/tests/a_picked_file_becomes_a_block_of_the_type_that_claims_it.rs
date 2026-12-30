use super::*;

/// Stores `bytes` for an editor of `holder`, as a file picked for it or dropped on it is
/// (`store_dropped`), and makes a block of it under the root (`import_stored`), of `kind`.
fn import(
    holder: Uuid,
    name: &str,
    bytes: &[u8],
    kind: Option<Uuid>,
) -> Result<(Uuid, Uuid), String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    store_dropped(holder, 1, bytes.to_vec(), true, move |stored| {
        let _ = sender.send(stored);
    });
    let part = receiver
        .recv()
        .expect("the store answers")
        .expect("the file is stored")
        .expect("its last chunk names its part");
    let stored = be_sdk_api::ops::encode(&part);
    let (sender, receiver) = std::sync::mpsc::channel();
    let block = Uuid::now_v7();
    import_stored(
        block,
        (name.to_owned(), stored),
        kind,
        be_block_graph::BlockParent::Root,
        None,
        || true,
        move |imported| {
            let _ = sender.send(imported);
        },
    );
    let imported = receiver.recv().expect("the import answers");
    imported.map(|block_type| (block, block_type))
}

fn imported(holder: Uuid, name: &str, bytes: &[u8], kind: Option<Uuid>) -> (Uuid, Uuid) {
    import(holder, name, bytes, kind).expect("the import succeeds")
}

fn read(block: Uuid) -> be_block_type_host::PlainFile {
    let (sender, receiver) = std::sync::mpsc::channel();
    plain_file(block, move |read| {
        let _ = sender.send(read);
    });
    receiver
        .recv()
        .expect("the read answers")
        .expect("the block reads as a file")
}

#[test]
fn a_picked_file_becomes_a_block_of_the_type_that_claims_it() {
    let harness = Harness::start();
    harness.connect();
    // Files are stored for an open block's editor.
    let holder = Uuid::new_v4();
    create(
        holder,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::default(),
        None,
        false,
    );
    open(holder, CounterContent::CONTENT_TYPE);
    add(holder, 1);
    wait_for_count(holder, 1);

    let picture = b"\x89PNG\r\n\x1a\n";
    let (photo, photo_type) = imported(holder, "beach", picture, None);
    assert_eq!(
        photo_type,
        be_type_image::ImageContent::CONTENT_TYPE,
        "the image type claims a picture, whatever it is called"
    );
    assert_eq!(read(photo).bytes, picture);

    let (book, book_type) = imported(
        holder,
        "Moby Dick.epub",
        b"PK\x03\x04\x14\x00\x00\x00book",
        None,
    );
    assert_eq!(
        book_type,
        be_type_workspace::FileContent::CONTENT_TYPE,
        "a file no other type claims is a file block"
    );
    assert_eq!(
        node(book).and_then(|node| node.metadata.name()),
        Some("Moby Dick.epub".to_owned()),
        "the block is named after the file"
    );
    let file = read(book);
    assert_eq!(
        file.name.as_deref(),
        Some("Moby Dick.epub"),
        "the file block keeps its file's name, whose extension picks the program that opens it"
    );
    assert_eq!(file.media_type, "application/epub+zip");
    assert_eq!(file.bytes, b"PK\x03\x04\x14\x00\x00\x00book");

    let (notes, notes_type) = imported(holder, "notes.md", b"# Notes\n\nA second line.\n", None);
    assert_eq!(
        notes_type,
        be_type_text::TextContent::CONTENT_TYPE,
        "the text type claims a .md"
    );
    assert_eq!(
        read(notes).bytes,
        b"# Notes\n\nA second line.\n",
        "the text block holds the file's text"
    );

    let file = Some(be_type_workspace::FileContent::CONTENT_TYPE);
    let (_, chosen_type) = imported(holder, "notes.md", b"# Notes\n", file);
    assert_eq!(
        Some(chosen_type),
        file,
        "a file chosen for a kind of block is made one, whichever type claims it"
    );

    let image = Some(be_type_image::ImageContent::CONTENT_TYPE);
    assert_eq!(
        import(holder, "notes.md", b"# Notes\n", image),
        Err("notes.md can't be read as this kind of block.".to_owned()),
        "one chosen for a kind that does not claim it makes no block"
    );
    assert_eq!(
        import(holder, "beach.png", picture, Some(Uuid::new_v4())),
        Err("No app here has this kind of block.".to_owned())
    );
}
