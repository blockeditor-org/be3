use be_block_content::{EditorView, EditorViewContent, LiveEdit, ViewStateKind};
use be_wasm_schema::Schema;

use super::*;
use crate::HostContent;

mod view_state_that_moves_goes_as_its_first_write_and_its_last;
mod view_state_written_with_an_edit_goes_once_it_is_answered;

const REFRESH: Duration = Duration::from_micros(8_333);

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Scrolled(u32);

impl ViewStateKind for Scrolled {
    const ID: Uuid = Uuid::from_u128(1);
}

/// An editor with a view block it keeps where it is scrolled to in.
struct Fixture {
    editor: EditorCore,
    view: Uuid,
    /// What the host heard of the view block.
    heard: EditorViewContent,
}

impl Fixture {
    fn new() -> Self {
        crate::clock::restart();
        let host = EditorHost::default();
        let view = Uuid::from_u128(7);
        host.set_view_block(Some(view));
        let editor = EditorCore::new(host.clone(), Uuid::from_u128(8));
        let _ = editor.view_content().map(|view| view.pump());
        let heard = EditorView::document(None);
        host.set_content_of(view, HostContent::of(&heard));
        Self {
            editor,
            view,
            heard,
        }
    }

    /// A frame of two of its views, `after` the one before, which writes `scrolled` if it scrolls.
    fn frame(&mut self, after: Duration, scrolled: Option<u32>) {
        crate::clock::step(after);
        // Once for each of its views the frame shows.
        self.editor.begin_frame();
        self.editor.begin_frame();
        if let Some(scrolled) = scrolled {
            self.editor.set_view_state(Some(&Scrolled(scrolled)));
        }
        self.editor.host().settle_view_state();
    }

    /// Enough frames that write nothing for a movement to be over.
    fn rest(&mut self) {
        for _ in 0..4 {
            self.frame(Duration::ZERO, None);
        }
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
        let kept = self.heard.root().view_state::<Scrolled>()?;
        Some(kept.expect("it decodes").0)
    }

    fn kept(&self) -> Option<u32> {
        let view = self.editor.view_content().expect("it has a view block");
        let kept = view
            .read(|view| view.root().view_state::<Scrolled>())
            .expect("it was read")?;
        Some(kept.expect("it decodes").0)
    }
}
