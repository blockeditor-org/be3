use super::*;
use be_block::{ThumbnailContent, ThumbnailHeader};
use be_lib_parts::{ChunkRef, Hash, LoadedPart, NodeRef, Part, PartRef, Stored};

fn header(source: &[u8]) -> ThumbnailHeader {
    ThumbnailHeader {
        source: source.to_vec(),
        app: "be3.canvas".to_owned(),
        light: false,
        width: 2,
        height: 1,
        intrinsic: None,
        empty: false,
    }
}

/// `content` as a replica loads it from its saved commit: its header and its picture each a
/// saved part, the picture's `picture`.
fn saved(content: &ThumbnailContent, picture: PartRef) -> ThumbnailContent {
    let bytes = content.encode();
    let start = (bytes.len() - content.data().len()) as u64;
    let part = |reference, start| LoadedPart {
        reference,
        start,
        children: Vec::new(),
        references: Vec::new(),
    };
    let stored = Stored {
        root: Some(LoadedPart {
            reference: PartRef::Node(NodeRef {
                hash: Hash::of(b"the root"),
                length: bytes.len() as u64,
            }),
            start: 0,
            references: Vec::new(),
            children: vec![
                part(
                    PartRef::Chunk(ChunkRef {
                        hash: Hash::of(b"the header"),
                        length: u32::try_from(start).unwrap(),
                    }),
                    0,
                ),
                part(picture, start),
            ],
        }),
        bytes,
    };
    ThumbnailContent::from_stored(&stored).expect("a thumbnail loads")
}

/// A render whose picture's bytes are the ones the thumbnail holds already (content changed
/// that the preview does not show) seals only a new header, reusing the saved picture; one that
/// changes nothing writes nothing; a new picture is written whole.
#[test]
fn a_thumbnail_drawn_again_with_the_same_picture_seals_only_its_header() {
    let picture = PartRef::Chunk(ChunkRef {
        hash: Hash::of(b"the picture"),
        length: 9,
    });
    let kept = saved(
        &ThumbnailContent::new(header(b"before"), b"a picture".to_vec()),
        picture,
    );

    let drawn = ThumbnailContent::new(header(b"after"), b"a picture".to_vec());
    let next =
        thumbnails::next_content(Some(kept.clone()), drawn).expect("a new header is written");
    assert_eq!(next.header(), &header(b"after"));
    let Part::Node { parts, .. } = next.parts() else {
        panic!("a thumbnail is saved as a node of parts");
    };
    assert_eq!(
        parts[1],
        Part::Reused(picture),
        "the saved picture is reused"
    );

    let same = ThumbnailContent::new(header(b"before"), b"a picture".to_vec());
    assert!(thumbnails::next_content(Some(kept.clone()), same).is_none());

    let new = ThumbnailContent::new(header(b"after"), b"another".to_vec());
    let next = thumbnails::next_content(Some(kept), new).expect("a new picture is written");
    assert_eq!(next.data(), b"another");
    assert!(thumbnails::next_content(None, ThumbnailContent::default()).is_some());
}
