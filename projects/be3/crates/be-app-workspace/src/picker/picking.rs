use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_sdk_beui::be_block::Home;
use be_sdk_beui::be_sdk_ui::BlockCatalog;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::sheet_stands_at;
use be_sdk_beui::placer::Placer;
use be_sdk_beui::{
    BlockInfo, BlockParent, BlockQuery, ChildState, CreationProgress, Editor, ImportedBlock,
    LiveExt, NewBlock, OpenPicker, PickPurpose, Search, SearchResults, SettingsExt, Task,
};
use uuid::Uuid;

use super::model::{Importing, Panel, Pick, PickAction, PickError, PickOutcome};
use super::rows::{IMPORT, UNFILED, goes_in, made_here, template_of, tile_key};
use be_type_workspace::FolderContent;

/// How far up a block's folder is looked for.
const DEEPEST: usize = 64;

struct State {
    next_ask: Cell<u64>,
    /// The file asked for and not there yet, which goes as the pick ends.
    file: RefCell<Option<Task>>,
    /// The last answer to what is typed.
    found: RefCell<Option<(Search, SearchResults)>>,
}

#[derive(Clone, Copy)]
pub struct Picker {
    state: Stored<State>,
    editor: Editor,
    held: Signal<Option<Pick>>,
    /// What is typed into its field.
    pub(crate) query: Signal<String>,
    pub(crate) sheet: bool,
    /// The page shown where that is New, whose card is as high as what it offers.
    pub(crate) makes: NodeRef,
}

impl Picker {
    pub fn new(editor: Editor, request: OpenPicker) -> Self {
        if let Some(height) = request.sheet {
            sheet_stands_at(height as f32);
        }
        let sheet = request.sheet.is_some();
        let asked = match (&request.filter.purpose, &request.filter.block_types[..]) {
            (PickPurpose::New(_), [kind]) => Some(*kind),
            _ => None,
        };
        let picker = Self {
            state: store(State {
                next_ask: Cell::new(0),
                file: RefCell::new(None),
                found: RefCell::new(None),
            }),
            editor,
            held: create_signal(Some(Pick::new(request))),
            query: create_signal(String::new()),
            sheet,
            makes: NodeRef::new(),
        };
        // New of one kind has nothing left to choose, so it is made as soon as the kinds are known.
        let making = StoredCell::new(false);
        create_effect(move || {
            let kind = asked.filter(|_| !making.get());
            let types = editor.block_types().get();
            if let Some(template) = kind.and_then(|kind| template_of(&types, kind)) {
                making.set(true);
                untrack(|| picker.act(PickAction::Make(template)));
            }
        });
        picker
    }

    pub(crate) fn editor(&self) -> Editor {
        self.editor
    }

    pub(crate) fn held(&self) -> Memo<Option<Pick>> {
        let held = self.held;
        create_memo(move || held.get())
    }

    /// Whether a block was asked for, which may take a moment.
    pub(crate) fn busy(&self) -> Memo<bool> {
        let held = self.held;
        create_memo(move || held.with(|held| held.as_ref().is_some_and(Pick::busy)))
    }

    /// Whether it makes a block, which it answers with though it is asked to close.
    pub(crate) fn making(&self) -> Memo<bool> {
        let held = self.held;
        create_memo(move || held.with(|held| held.as_ref().is_some_and(Pick::making)))
    }

    /// The block being made takes longer than what comes at once.
    pub(crate) fn late(&self) {
        self.held.update(|held| {
            if let Some(held) = held {
                held.late = held.busy();
            }
        });
    }

    /// Whether its list shows.
    pub(crate) fn choosing(&self) -> Memo<bool> {
        let held = self.held;
        create_memo(move || held.with(|held| held.as_ref().is_some_and(Pick::choosing)))
    }

    /// What is typed, if anything is.
    pub(crate) fn typed(&self) -> Option<String> {
        let typed = self.query.with(|query| query.trim().to_owned());
        (!typed.is_empty()).then_some(typed)
    }

    /// Where what is made goes; none while that is not known.
    pub(crate) fn place(&self, held: &Pick) -> Option<BlockParent> {
        match &held.filter.purpose {
            PickPurpose::Put => Some(held.parent),
            PickPurpose::New(place) => Some(*place),
            PickPurpose::Move(_) => None,
            // It is told the document shown, not where that lies.
            PickPurpose::GoTo { place, .. } => {
                let folder = self.folder_from(place.block())?;
                let folder = folder.and_then(|folder| self.info(folder));
                let folder = folder.filter(|folder| folder.can_edit() && !folder.deleted);
                Some(folder.map_or(BlockParent::Unfiled, |it| BlockParent::Block(it.id)))
            }
        }
    }

    /// Whether `held` offers to make something: to go to what one makes takes files of one's own,
    /// which a guest has none of.
    pub(crate) fn makes(&self, held: &Pick) -> bool {
        match held.filter.purpose {
            PickPurpose::GoTo { .. } => self.place(held).is_some_and(|place| {
                matches!(place, BlockParent::Block(_)) || self.my_files().is_some()
            }),
            PickPurpose::Put | PickPurpose::New(_) => held.page.panel != Panel::Link,
            PickPurpose::Move(_) => false,
        }
    }

    /// The first folder from `block` up, itself one or not.
    fn folder_from(&self, block: Option<Uuid>) -> Option<Option<Uuid>> {
        let types = self.types();
        let mut at = block;
        for _ in 0..DEEPEST {
            let Some(id) = at else { break };
            if !self.known(id) {
                return None;
            }
            let Some(info) = self.info(id) else { break };
            if goes_in(&types, info.block_type) {
                return Some(Some(id));
            }
            at = info.parent.and_then(BlockParent::block);
        }
        Some(None)
    }

    /// The block that something found goes into and those that lies in, as far as they are known:
    /// none of them may go there. None where what is found is gone to.
    pub(crate) fn above(&self, held: &Pick) -> Vec<Uuid> {
        let mut above = Vec::new();
        let mut at = match held.filter.purpose {
            PickPurpose::GoTo { .. } | PickPurpose::Move(_) => None,
            PickPurpose::Put | PickPurpose::New(_) => self.place(held).and_then(BlockParent::block),
        };
        while let Some(id) = at.filter(|id| !above.contains(id)) {
            above.push(id);
            let info = self.info(id);
            at = info
                .and_then(|info| info.parent)
                .and_then(BlockParent::block);
        }
        above
    }

    pub(crate) fn types(&self) -> Rc<BlockCatalog> {
        self.editor.block_types().get()
    }

    pub(crate) fn info(&self, id: Uuid) -> Option<BlockInfo> {
        self.watched(BlockQuery::Block(id))
            .ok()
            .and_then(|list| list.into_iter().next())
            .or_else(|| self.editor.info(id).get())
    }

    /// Whether the host has said what the block is, or that it cannot.
    pub(crate) fn known(&self, id: Uuid) -> bool {
        !matches!(self.watched(BlockQuery::Block(id)), Err(Pending::Loading))
            || self.editor.info(id).get().is_some()
    }

    /// Whether what holds each hit is known, which show together.
    pub(crate) fn knows_hits(&self, found: &SearchResults) -> bool {
        found.hits.iter().all(|hit| self.known(hit.block_id))
    }

    fn watched(&self, query: BlockQuery) -> Ready<Vec<BlockInfo>> {
        self.editor.blocks(query).get()
    }

    /// Whether what `held` opens with is known: where it makes, and what it lists.
    pub(crate) fn listed(&self, held: &Pick) -> bool {
        if let PickPurpose::Move(moved) = &held.filter.purpose {
            let places = self.editor.search(self.search_places(moved));
            return places.get().is_some();
        }
        let place = self.place(held);
        let named = place.is_some_and(|place| place.block().is_none_or(|it| self.known(it)));
        let search = self.search(held);
        named && search.is_none_or(|search| self.editor.search(search).get().is_some())
    }

    /// The names of the blocks `block` lies in, the outermost first.
    pub(crate) fn path(&self, block: &BlockInfo) -> Vec<String> {
        let types = self.types();
        let mut path = Vec::new();
        let mut parent = block.parent;
        while path.len() < DEEPEST {
            let above = match parent {
                Some(BlockParent::Block(above)) => self.info(above),
                Some(BlockParent::Unfiled) => {
                    path.push(UNFILED.to_owned());
                    None
                }
                _ => None,
            };
            let Some(above) = above else { break };
            path.push(above.label(&*types).name);
            parent = above.parent;
        }
        path.reverse();
        path
    }

    fn my_files(&self) -> Option<Uuid> {
        let editor = self.editor();
        let mine = be_sdk_beui::be_block::my_files(editor.organization_id(), editor.account_id());
        self.watched(BlockQuery::Roots)
            .unwrap_or_default()
            .into_iter()
            .any(|block| block.id == mine && be_sdk_beui::sections::is_workspace(&block))
            .then_some(mine)
    }

    pub(crate) fn templates_for(&self, parent: BlockParent) -> Vec<Uuid> {
        let Some(block) = parent.block().or_else(|| self.my_files()) else {
            return Vec::new();
        };
        self.editor
            .resolved_settings::<Home>(block)
            .with(|home| home.value().templates())
    }

    /// Keeps what was found for `search`, for back to show at once.
    pub(crate) fn keep_found(&self, search: Search, found: SearchResults) {
        *self.state.value().found.borrow_mut() = Some((search, found));
    }

    /// The picker as its page before shows it, drawn as that comes into sight beneath.
    pub(crate) fn before(&self) -> Self {
        let back = self.held.with_untracked(|held| held.as_ref()?.back());
        let query = back.as_ref().map(|held| held.page.query.clone());
        Self {
            held: create_signal(back),
            query: create_signal(query.unwrap_or_default()),
            makes: NodeRef::new(),
            ..*self
        }
    }

    fn ask_number(&self) -> u64 {
        let state = self.state.value();
        state.next_ask.set(state.next_ask.get() + 1);
        state.next_ask.get()
    }

    pub(crate) fn act(&self, action: PickAction) {
        let held = self.held.get_untracked();
        // While a block is made only closing is heard.
        let takes = |held: &Pick| !held.busy() || matches!(action, PickAction::Close);
        let Some(mut held) = held.filter(takes) else {
            return;
        };
        held.page.query = self.query.get_untracked();
        held.page
            .found
            .clone_from(&self.state.value().found.borrow());
        if let PickAction::Import | PickAction::CopyTemplate(_) | PickAction::Make(_) = action {
            self.withdraw_file();
            held.importing = None;
            held.late = false;
            if let PickPurpose::GoTo { .. } = held.filter.purpose {
                held.place = untrack(|| self.place(&held)).or(Some(BlockParent::Unfiled));
            }
        }
        let into = match (&action, &held.filter.purpose) {
            (PickAction::Choose(place), PickPurpose::Move(_)) => Some(place.id),
            (PickAction::Choose(_), PickPurpose::New(_))
            | (PickAction::Import | PickAction::CopyTemplate(_) | PickAction::Make(_), _) => {
                match (held.place, held.created_parent()) {
                    (Some(BlockParent::Block(into)), _) | (_, BlockParent::Block(into)) => {
                        Some(into)
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        if into.is_some_and(|into| self.refuses(&held, into)) {
            return;
        }
        // A kind made of a file asks for the file at once, as an import does, and takes no other.
        let row = match &action {
            PickAction::Make(template) => template.file.as_ref().map(|_| tile_key(template)),
            PickAction::CopyTemplate(template) => Some(template.to_string()),
            PickAction::Import => Some(IMPORT.to_owned()),
            _ => None,
        };
        if let Some(row) = row {
            let (picker, editor) = (*self, self.editor);
            let ask = self.ask_number();
            let parent = held.import_parent();
            let file = !matches!(action, PickAction::CopyTemplate(_));
            let name = held.name();
            let asked = match action {
                PickAction::CopyTemplate(template) => {
                    let copied = editor.copy_blocks(template, parent);
                    copied.map(|copied| {
                        copied.map(|copied| copied.map(|(block, kind)| made(block, kind, None)))
                    })
                }
                PickAction::Make(template) => {
                    editor.import_blocks(parent, Some(template.block_type))
                }
                _ => editor.import_blocks(parent, None),
            };
            let task = editor.then(asked, move |imported| {
                if let Some(held) = picker.held.get_untracked()
                    && held.importing.as_ref().is_some_and(|it| it.ask == ask)
                {
                    picker.state.value().file.take();
                    // One of a file has the file's name unless another was typed.
                    let named = imported.map(|imported| {
                        imported.map(|imported| {
                            let Some(name) = name else { return imported };
                            // Cut to what a name may be as it was typed.
                            editor.set_name(imported.block_id, Some(name.clone())).ok();
                            made(imported.block_id, imported.block_type, Some(name))
                        })
                    });
                    picker.resolve(held.imported(named));
                }
            });
            if file {
                *self.state.value().file.borrow_mut() = Some(task);
            }
            held.importing = Some(Importing { ask, row, file });
            self.resolve(PickOutcome::Open(Box::new(held)));
            return;
        }
        // A folder is made here, empty, where an import would land, and answered as one is.
        if let PickAction::Make(template) = &action
            && made_here(template)
        {
            let (editor, empty) = (self.editor, FolderContent::default());
            let name = held.name();
            let folder = match &name {
                Some(name) => {
                    editor.create_block(NewBlock::of(&empty, held.import_parent()).named(name))
                }
                None => editor.create(&empty, held.import_parent()),
            };
            let folder = made(folder, template.block_type, name);
            return self.resolve(held.imported(Ok(Some(folder))));
        }
        let shown = held.page.nth;
        match held.act(action) {
            PickOutcome::Open(held) => {
                if held.page.nth != shown {
                    self.query.set(held.page.query.clone());
                }
                self.resolve(PickOutcome::Open(held));
            }
            answered => self.resolve(answered),
        }
    }

    /// No longer waits for the file asked for: none chosen since makes a block.
    fn withdraw_file(&self) {
        if let Some(file) = self.state.value().file.take() {
            file.cancel();
        }
    }

    /// Whether nothing can be added to `container`, which the page then says.
    pub(crate) fn refuses(&self, held: &Pick, container: Uuid) -> bool {
        let Some(error) = untrack(|| self.refusal(held, container)) else {
            return false;
        };
        let mut held = held.clone();
        held.error = Some(error);
        self.resolve(PickOutcome::Open(Box::new(held)));
        true
    }

    /// Why nothing can be added to `container`: it was deleted or may no longer be changed, or
    /// offline this device does not hold it, whose content a block goes into it by.
    fn refusal(&self, held: &Pick, container: Uuid) -> Option<PickError> {
        let Some(info) = self.info(container) else {
            let told = held.place.is_some() || matches!(held.filter.purpose, PickPurpose::Move(_));
            let gone = self.watched(BlockQuery::Block(container));
            let gone = told && gone.is_ok_and(|it| it.is_empty());
            return gone.then(|| {
                let says = "It was deleted, or you can no longer open it.";
                PickError::refused("Can't add here", says)
            });
        };
        let name = info.name().unwrap_or_else(|| "This folder".to_owned());
        if info.deleted || !info.access.can_edit() {
            let says = match info.deleted {
                true => format!("{name} was deleted."),
                false => format!("You can no longer add to {name}."),
            };
            return Some(PickError::refused("Can't add here", says));
        }
        info.out_of_reach.then(|| {
            PickError::refused(
                "Can't add here while offline",
                format!(
                    "{name} hasn't been opened on this device, so nothing can be added to it \
                     while you're offline. Try again once you're back online."
                ),
            )
        })
    }

    /// What makes the block pressed says how far that is.
    pub(crate) fn creation_state(&self, state: &ChildState) {
        let Some(mut held) = self.held.get_untracked() else {
            return;
        };
        let parent = held.created_parent();
        if let (Some(creating), Some(child)) = (&mut held.creating, state.child)
            && !creating.sent
        {
            creating.sent = true;
            Placer::of(self.editor).commit_child(child, parent, creating.name.clone());
        }
        match (&state.creation, state.error.clone()) {
            (Some(made @ CreationProgress::Created(_)), _) => self.resolve(held.progressed(made)),
            (_, Some(error)) => self.resolve(held.progressed(&CreationProgress::Failed(error))),
            (Some(progress), None) => self.resolve(held.progressed(progress)),
            (None, None) => self.resolve(PickOutcome::Open(Box::new(held))),
        }
    }

    fn resolve(&self, outcome: PickOutcome) {
        match outcome {
            PickOutcome::Open(held) => {
                if self.held.get_untracked().as_ref() != Some(&*held) {
                    self.held.set(Some(*held));
                }
            }
            PickOutcome::Answered(answer, into) => {
                self.withdraw_file();
                self.held.set(None);
                if let (Ok(Some(_)), Some((block, block_type, container))) = (&answer, into) {
                    self.editor.place_block(
                        block,
                        block_type,
                        BlockParent::Block(container),
                        false,
                    );
                }
                Placer::of(self.editor).answer_pick(answer);
            }
        }
    }
}

fn made(block: Uuid, block_type: Uuid, name: Option<String>) -> ImportedBlock {
    ImportedBlock {
        block_id: block,
        block_type,
        name,
    }
}
