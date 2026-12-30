use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::be_block_model::ObjectId;
use be_wasm_schema::Schema;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use be_sdk_beui::BlockQuery;
use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::{BlockList, EditorExt, LiveExt, Person};
use be_sdk_beui::{ChildState, ContentProjection, Editor, Entered};
use be_sdk_text::SharedCaret;
use be_sdk_text::live_text::Synced;
use beui::Vec2;
use beui::reactive::*;
use beui::styled::TextAreaState;
use beui_text_editor_core::{EditorCommand, TextLanguage};
use uuid::Uuid;

use crate::document::{BlockDocument, TextBody, inside_block_url};
use crate::presence::TextCursor;

use super::embeds::{ResolvedEmbed, image_embed_directive, resolve_embeds};
use be_type_image::ImageContent;
use be_type_text::{TextBlock, TextContent};

/// Whether the gutter of line numbers is shown, kept in the view's state.
#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
pub(crate) struct LineNumbers(pub bool);

impl ViewStateKind for LineNumbers {
    const ID: Uuid = Uuid::from_u128(0x7465_7874_2d6c_696e_652d_6e75_6d00_0001);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct FocusedEmbed {
    pub id: Uuid,
    /// Which of the text's widgets it is, as one block may be embedded twice.
    pub widget: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct State {
    editable: Memo<bool>,
    pub editor: Editor,
    pub block_id: Uuid,
    pub organization_id: Uuid,
    link_base: Memo<String>,
    pub text: TextAreaState,
    pub embed_sizes: Signal<HashMap<Uuid, Vec2>>,
    /// The embed that was entered.
    pub entered: Signal<Entered<FocusedEmbed>>,

    pub embeds: Signal<Vec<ResolvedEmbed>>,
    pub hex_view: Signal<bool>,
    /// Whether the gutter of line numbers is shown: a choice of this view, kept in its state
    /// (`LineNumbers`), not in the text. Off until it is chosen.
    pub line_numbers: Memo<bool>,
    pub hex_insert_mode: Signal<bool>,
    /// Set once the text has first been read from its block, with the caret at its start.
    pub loaded: Signal<bool>,
    /// Set once the position saved for the text was put back (or there was none), after which a
    /// place it was opened at may take the caret (`select_where_opened`).
    pub position_restored: Signal<bool>,
    /// Who else is in the text.
    pub people: Memo<Vec<Person>>,
    /// Where the others are in it, none while it is not in view.
    pub remote_cursors: Memo<Vec<(Person, SharedCaret)>>,
    inner: Stored<Inner>,
}

pub(crate) struct Inner {
    content: ContentProjection<TextContent>,
    adopted: Cell<bool>,
    pub document: Arc<BlockDocument>,
    pub dependencies: BlockList,
    pub embed_children: RefCell<HashMap<FocusedEmbed, ChildState>>,
    published_cursor: Cell<Option<TextCursor>>,
    /// The view had the keyboard when a text of it last looked: one built anew, back from its bytes,
    /// was not given it.
    pub had_keyboard: Cell<bool>,
    /// Where the caret is as long as nobody put it there: at the start of the text, or where the view
    /// had it as it was given the keyboard.
    pub unplaced_caret: Cell<usize>,
    pub hex_pending_nibble: Cell<Option<u8>>,
    pub hex_selection_anchor: Cell<Option<usize>>,
}

impl State {
    /// The language the text names, which may be one the editor takes as plain.
    pub fn named_language(&self) -> Memo<be_type_text::TextLanguage> {
        self.inner()
            .content
            .field(ObjectId::ROOT, TextBlock::LANGUAGE)
    }

    pub fn new(editor: Editor) -> Self {
        let block_id = editor.block_id();
        let content = editor.content_signal::<TextContent>(editor.block_id());
        content.record();
        let document = Arc::new(BlockDocument::new(TextBody));
        let text =
            TextAreaState::new(Arc::clone(&document) as Arc<dyn beui_text_editor_core::Document>);
        text.with_core_mut(|core| core.config.inside_atomic_unit = inside_block_url);
        let dependencies = editor.blocks(BlockQuery::References(block_id));
        let embeds = create_signal(Vec::new());
        let hex_view = create_signal(false);
        let kept_line_numbers = editor.view_state::<LineNumbers>();
        let line_numbers = create_memo(move || {
            kept_line_numbers
                .get()
                .ok()
                .flatten()
                .is_some_and(|kept| kept.0)
        });
        let hex_insert_mode = create_signal(false);
        let peers = editor.peers::<TextCursor>().signal();
        let people = editor.people();
        let visible = editor.visible().signal();
        let remote_cursors = create_memo(move || {
            if !visible.get() {
                return Vec::new();
            }
            let cursors = peers.get();
            let caret = |person: &Person| {
                let cursor = cursors
                    .iter()
                    .find(|(client, _)| *client == person.client)?;
                Some(cursor.1.caret)
            };
            let people = people.get().into_iter();
            people
                .filter_map(|person| Some((person, caret(&person)?)))
                .collect()
        });
        let entered = create_signal(Entered::default());
        let embed_sizes = create_signal(HashMap::new());
        let (may_edit, locked) = (
            editor.editable().signal(),
            content.project(|text| text.is_locked(ObjectId::ROOT)),
        );
        let editable = create_memo(move || may_edit.get() && !locked.get());
        let state = Self {
            editable,
            organization_id: editor.organization_id(),
            link_base: editor.link_base().signal(),
            people,
            remote_cursors,
            editor,
            block_id,
            text,
            embed_sizes,
            entered,
            embeds,
            hex_view,
            line_numbers,
            hex_insert_mode,
            loaded: create_signal(false),
            position_restored: create_signal(false),
            inner: store(Inner {
                content,
                adopted: Cell::new(false),
                document,
                dependencies,
                embed_children: RefCell::new(HashMap::new()),
                published_cursor: Cell::new(None),
                had_keyboard: Cell::new(false),
                unplaced_caret: Cell::new(0),
                hex_pending_nibble: Cell::new(None),
                hex_selection_anchor: Cell::new(None),
            }),
        };
        let edited = state.text.content();
        create_effect(move || {
            edited.track();
            let Some(inner) = state.inner.try_value() else {
                return;
            };
            inner.content.track();
            untrack(|| state.pump());
        });
        state
    }

    /// Whether the text takes edits here: who shows it may edit, and this build reads all it says
    /// of itself, such as its indentation.
    pub fn editable(&self) -> Memo<bool> {
        self.editable
    }

    pub fn inner(&self) -> Rc<Inner> {
        self.inner.value()
    }

    pub fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }

    pub fn pump(&self) {
        let inner = self.inner();
        let first = !inner.adopted.get();
        let synced = inner.document.sync(&inner.content.live(), first);
        match synced {
            Synced::Waiting => return,
            Synced::External | Synced::Unchanged => self.text.sync(),
        }
        inner.adopted.set(true);
        if first {
            let start = self.text.with_core(|core| core.position(0));
            self.text.execute(EditorCommand::SetSelection {
                anchor: start,
                focus: start,
            });
            self.loaded.set(true);
        }
    }

    pub fn enter_embed(&self, key: FocusedEmbed) {
        self.entered.set(self.entered.get_untracked().enter(key));
    }

    pub fn leave_embed(&self) {
        self.entered.set(self.entered.get_untracked().leave());
    }

    pub fn refresh_embeds(&self) {
        let resolved = resolve_embeds(self);
        self.embeds.set(resolved);
    }

    pub fn toggle_hex_view(&self) {
        let inner = self.inner();
        let next = !self.hex_view.get_untracked();
        self.hex_view.set(next);
        inner.hex_pending_nibble.set(None);
        inner.hex_selection_anchor.set(None);
        self.leave_embed();
        if next {
            self.text.close_find();
        }
    }

    /// Shows the gutter of line numbers if it is hidden, else hides it, for this view.
    pub fn toggle_line_numbers(&self) {
        let shown = !self.line_numbers.get_untracked();
        self.editor.view_state().set(Some(LineNumbers(shown)));
    }

    pub fn create_image_block(&self, image: &ImageContent) -> Uuid {
        self.editor.create(image, self.editor.here())
    }

    /// Embeds a block where the caret is, which goes behind it. A picture gets a line of its own,
    /// which shows it, and so does a block put on an empty line; one put among words stays there
    /// as a link. It is a step of its own to undo.
    ///
    /// With several carets it goes to the first, which is left alone: one block is embedded once.
    pub fn embed(&self, id: Uuid, block_type: Uuid, name: &str) {
        let markdown = self.text.language().get_untracked() == TextLanguage::Markdown;
        let link_base = self.link_base.get_untracked();
        if let [first, _, ..] = &self.text.selection_ranges()[..] {
            self.text.select(first.clone());
        }
        let mut directive =
            image_embed_directive(&link_base, self.organization_id, &id, name, markdown);
        if markdown {
            let (before, after) = self.blank_beside_the_caret();
            if block_type == ImageContent::CONTENT_TYPE || (before && after) {
                let above = if before { "" } else { "\n" };
                directive = format!("{above}{directive}\n");
            }
        }
        self.text.end_undo_group();
        self.text
            .execute(EditorCommand::InsertText(directive.as_bytes()));
        self.text.end_undo_group();
        self.text.reveal_cursor();
    }

    /// Whether the text shows as text, not bytes, and may be changed: what its actions wait for.
    pub fn text_edits(&self) -> Memo<bool> {
        let (hex, editable) = (self.hex_view, self.editable);
        create_memo(move || !hex.get() && editable.get())
    }

    /// Whether the caret's line is blank before it, and after it.
    fn blank_beside_the_caret(&self) -> (bool, bool) {
        let bytes = self.text.bytes();
        let at = self.text.selection_ranges().into_iter().next();
        let at = at.unwrap_or(0..0);
        let within = |byte: &&u8| **byte != b'\n';
        let (before, after) = (&bytes[..at.start], &bytes[at.end..]);
        (
            (before.iter().rev().take_while(within)).all(u8::is_ascii_whitespace),
            (after.iter().take_while(within)).all(u8::is_ascii_whitespace),
        )
    }

    /// Brings where the person of `client` is into view.
    pub fn go_to(&self, client: u64) {
        let remote = self.remote_cursors.get_untracked().into_iter();
        let at = remote
            .filter(|(person, _)| person.client == client)
            .find_map(|(_, caret)| self.text.with_core(|core| core.position_index(caret.focus)));
        if let Some(byte) = at {
            self.text.reveal(byte);
        }
    }

    pub fn publish_cursor(&self, visible: bool) {
        let inner = self.inner();
        if !visible {
            if inner.published_cursor.take().is_some() {
                self.editor.show::<TextCursor>(None);
            }
            return;
        }
        let Some(caret) = SharedCaret::of(self.text) else {
            return;
        };
        let published = TextCursor { caret };
        if inner.published_cursor.get() != Some(published) {
            inner.published_cursor.set(Some(published));
            self.editor.show(Some(&published));
        }
    }
}
