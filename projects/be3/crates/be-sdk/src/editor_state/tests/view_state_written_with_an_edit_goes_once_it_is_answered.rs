use super::*;
use crate::{EditorOperation, ToEditor};

/// A word typed moves the caret, and the scroll a frame later: both go as one edit, as soon as the
/// word is answered, and not once frames that show nothing new were drawn.
#[test]
fn view_state_written_with_an_edit_goes_once_it_is_answered() {
    let mut fixture = Fixture::new();
    let host = fixture.editor.host().clone();
    for word in 0..3 {
        let edit = vec![word as u8];
        host.operate_content(edit.clone());
        fixture.frame(REFRESH, Some(word * 2));
        fixture.frame(REFRESH, Some(word * 2 + 1));
        assert_eq!(fixture.sent(), 0, "word {word} is on its way");
        host.receive_from_replica(
            None,
            ToEditor::Operations(vec![EditorOperation {
                landed: be_block_content::Landed::On {
                    operation: edit,
                    unsettled: 0,
                },
                mine: true,
            }]),
        );
        assert_eq!((fixture.sent(), fixture.heard()), (1, Some(word * 2 + 1)));
    }
}
