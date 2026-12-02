use super::*;
use crate::{LiveEdit, Root};
use be_block_model::{Document, Model, ObjectId, Text};

#[derive(Clone, Debug, Default, Model, PartialEq)]
struct Note {
    body: Text,
}

impl Root for Note {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6e6f_7465_2d68_616e_642d_6564_6974_7321);
}

const CLIENT: u64 = 7;

/// Types `typed` at `index` of the live note, as an editor does: at the positions typing made.
fn typed(live: &mut Document<Note>, index: usize, typed: &str) {
    let body = live.text(ObjectId::ROOT, Note::BODY).expect("a body");
    let op = body
        .insert(CLIENT, index, typed.as_bytes().to_vec())
        .expect("typing changes the body");
    live.apply(&Note::BODY.edit(ObjectId::ROOT, op).into());
}

fn body(document: &Document<Note>) -> String {
    document.root().body.to_str_lossy().into_owned()
}

/// A value changed by hand from a state read as bytes (whose text names fresh positions, none
/// of them those typing made) lands on the live text all the same, and what was typed after
/// that state was read stays.
#[test]
fn a_hand_edit_lands_on_text_typed_since_and_keeps_what_others_typed() {
    let mut live = Document::new(&Note {
        body: Text::new("abc"),
    });
    typed(&mut live, 3, "def");
    typed(&mut live, 0, "XY");
    let base = Document::<Note>::from_bytes(&live.to_bytes()).expect("the bytes decode");
    let wanted = Document::new(&Note {
        body: Text::new("XYabZdef"),
    });
    typed(&mut live, 8, "!");

    let operations = Document::operations_toward(&live, &base, &wanted).expect("a document can");
    for operation in &operations {
        LiveEdit::apply(&mut live, operation);
    }
    assert_eq!(body(&live), "XYabZdef!");
}
