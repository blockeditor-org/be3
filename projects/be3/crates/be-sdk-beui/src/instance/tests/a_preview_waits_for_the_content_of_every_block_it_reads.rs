use super::*;
use crate::EditorExt;
use be_type_presentation::PresentationContent;
use beui::reactive::*;
use beui::styled::*;

const OTHER: Uuid = Uuid::from_u128(7);

/// Shows its own block's content and another's, in its preview.
struct ReadingRoot;

#[component]
impl crate::BeuiRoot for ReadingRoot {
    #[component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        let _ = editor;
        view! {
            <beui::styled::Root>
                <Frame />
            </beui::styled::Root>
        }
    }

    #[component]
    fn Preview(editor: crate::Editor) -> beui::NodeId {
        for block in [editor.block_id(), OTHER] {
            let _ = editor.content_signal::<PresentationContent>(block);
        }
        Frame().build()
    }
}

/// Its picture would be kept with nothing where the other's content shows.
#[test]
fn a_preview_waits_for_the_content_of_every_block_it_reads() {
    let mut session = session::<ReadingRoot>(Uuid::new_v4());
    show_docked(&mut session, &[(View::MAIN, 0), (View::PREVIEW, 1)], false);
    let loading = |session: &mut EditorSession| {
        session.frame(&[ViewId::PREVIEW]);
        session.frame(&[ViewId::PREVIEW])[0].loading
    };
    assert!(loading(&mut session), "neither has come");
    let deck = be_sdk::testing::HostContent::of(&PresentationContent::default());
    session.host().set_block_content(deck.clone());
    assert!(loading(&mut session), "the other's has yet to");
    session.host().set_content_of(OTHER, deck);
    assert!(!loading(&mut session));
}
