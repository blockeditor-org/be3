use be_block_content::{EditorView, EditorViewContent, LiveEdit, ViewStateKind};
use be_wasm_schema::Schema;
use std::time::Duration;

use super::*;
use crate::host::HostContent;
use crate::toolkit::Toolkit;

mod how_an_editor_is_shown_is_told_once_all_of_it_is_set_and_to_no_other_editor;
mod only_an_editor_someone_looks_at_shows_its_user_as_active;
mod view_state_is_sent_once_it_is_still_and_every_few_seconds_at_least;
mod view_state_waiting_goes_at_once_as_its_editor_hides_closes_or_is_put_away;

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Scrolled(u32);

impl ViewStateKind for Scrolled {
    const ID: Uuid = Uuid::from_u128(1);
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Caret(u32);

impl ViewStateKind for Caret {
    const ID: Uuid = Uuid::from_u128(2);
}

/// An editor with a view block it keeps where it is scrolled to in.
struct Fixture {
    editor: OwnedEditor,
    view: Uuid,
    /// What the host heard of the view block.
    heard: EditorViewContent,
}

impl Fixture {
    fn new() -> Self {
        crate::clock::restart();
        let host = Host::default();
        let view = Uuid::from_u128(7);
        host.set_view_block(Some(view));
        let editor = crate::testing::open(&host, Uuid::from_u128(8));
        let _ = editor.view_content().map(|view| view.pump());
        let heard = EditorView::document(None);
        host.set_content_of(view, HostContent::of(&heard));
        Self {
            editor,
            view,
            heard,
        }
    }

    /// A frame `after` the one before, which writes `scrolled` if it scrolls. How long after it the
    /// next is asked for.
    fn frame(&mut self, after: Duration, scrolled: Option<u32>) -> Option<Duration> {
        crate::clock::step(after);
        Toolkit::of(*self.editor).begin_frame();
        if let Some(scrolled) = scrolled {
            self.editor.set_view_state(None, Some(&Scrolled(scrolled)));
        }
        self.editor.host().settle_view_state()
    }

    /// How many edits the host was sent since this was last asked.
    fn sent(&mut self) -> usize {
        let sent = self.editor.host().take_content_operations_of(self.view);
        for operation in &sent {
            let operation = EditorViewContent::decode_operation(operation).expect("it is an edit");
            self.heard.apply(&operation);
        }
        sent.len()
    }

    fn heard(&self) -> Option<u32> {
        let kept = self.heard.root().view_state::<Scrolled>(None)?;
        Some(kept.expect("it decodes").0)
    }

    fn heard_caret(&self) -> Option<u32> {
        let kept = self.heard.root().view_state::<Caret>(None)?;
        Some(kept.expect("it decodes").0)
    }

    fn kept(&self) -> Option<u32> {
        let view = self.editor.view_content().expect("it has a view block");
        let kept = view
            .read(|view| view.root().view_state::<Scrolled>(None))
            .expect("it was read")?;
        Some(kept.expect("it decodes").0)
    }
}
