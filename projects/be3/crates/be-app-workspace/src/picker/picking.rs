use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use be_sdk_beui::be_block::Home;
use be_sdk_beui::be_sdk_ui::BlockCatalog;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::sheet_stands_at;
use be_sdk_beui::placer::Placer;
use be_sdk_beui::{
    BlockInfo, BlockParent, BlockQuery, ChildState, CreationProgress, Editor, ImportedBlock,
    LiveExt, NewBlock, OpenPicker, Search, SearchResults, SettingsExt, Task,
};
use uuid::Uuid;

use super::model::{Importing, Pick, PickAction, PickError, PickOutcome, made_here, tile_key};
use super::rows::{IMPORT, goes_in};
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
}

impl Picker {
    pub fn new(editor: Editor, request: OpenPicker) -> Self {
        if let Some(height) = request.sheet {
            sheet_stands_at(height as f32);
        }
        let sheet = request.sheet.is_some();
        Self {
            state: store(State {
                next_ask: Cell::new(0),
                file: RefCell::new(None),
                found: RefCell::new(None),
            }),
            editor,
            held: create_signal(Some(Pick::new(request))),
            query: create_signal(String::new()),
            sheet,
        }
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

    /// The folder the pick is in, none within at the top; none while that is not known.
    pub(crate) fn folder(&self, held: &Pick) -> Option<Option<Uuid>> {
        if let Some(at) = held.page.at {
            return Some(at);
        }
        match held.page.place {
            // One that goes somewhere is told the document shown, not where it lies.
            Some(BlockParent::Block(shown)) if held.filter.recent.is_some() => {
                self.folder_from(Some(shown))
            }
            Some(BlockParent::Block(place)) => self.known(place).then_some(Some(place)),
            Some(_) => Some(None),
            None => self.folder_from(held.parent.block()),
        }
    }

    /// The folder that `folder` lies in, none within for one at the top; none while that is not
    /// known.
    fn out_of(&self, folder: Uuid) -> Option<Option<Uuid>> {
        if !self.known(folder) {
            return None;
        }
        let info = self.info(folder);
        self.folder_from(info.and_then(|info| info.parent?.block()))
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

    /// The block `parent` names and those it lies in, as far as they are known.
    pub(crate) fn above(&self, parent: BlockParent) -> Vec<Uuid> {
        let mut above = Vec::new();
        let mut at = parent.block();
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

    fn watched(&self, query: BlockQuery) -> Ready<Vec<BlockInfo>> {
        self.editor.blocks(query).get()
    }

    /// What is in the folder, in its order.
    pub(crate) fn children(&self, folder: Uuid) -> Ready<Vec<BlockInfo>> {
        let mut children = self.watched(BlockQuery::Children(folder))?;
        let order = self.info(folder).map(|info| info.references);
        let order = order.unwrap_or_default();
        let at: HashMap<Uuid, usize> = order.into_iter().zip(0..).collect();
        children.sort_by_key(|child| at.get(&child.id).copied().unwrap_or(usize::MAX));
        Ok(children)
    }

    /// Whether the folders `held` shows are known, and what is in the one it is in.
    pub(crate) fn listed(&self, held: &Pick) -> bool {
        let answered = |query| !matches!(self.watched(query), Err(Pending::Loading));
        let folder = self.folder(held);
        folder.is_some_and(|folder| folder.is_none_or(|id| answered(BlockQuery::Children(id))))
            && answered(BlockQuery::Roots)
    }

    /// The blocks at the top, and those shared with the account.
    pub(crate) fn top(&self) -> (Vec<BlockInfo>, Vec<BlockInfo>) {
        [BlockQuery::Roots, BlockQuery::Shared]
            .map(|query| self.watched(query).unwrap_or_default())
            .into()
    }

    fn my_files(&self) -> Option<Uuid> {
        let editor = self.editor();
        let mine = be_sdk_beui::be_block::my_files(editor.organization_id(), editor.account_id());
        self.top()
            .0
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

    /// The folder over the one `held` shows, none within for the top; none where it shows no
    /// folder, or that is not known yet.
    pub(crate) fn above_shown(&self, held: &Pick) -> Option<Option<Uuid>> {
        self.out_of(self.folder(held).flatten()?)
    }

    /// Whether going out of the folder shown leads to the page before, as back does.
    pub(crate) fn out_is_back(&self) -> bool {
        untrack(|| {
            let held = self.held.get();
            let Some((out, before)) =
                held.and_then(|held| Some((self.above_shown(&held)?, held.back()?)))
            else {
                return false;
            };
            before.page.query.is_empty() && self.folder(&before) == Some(out)
        })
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
        let action = match action {
            PickAction::Out => match untrack(|| self.above_shown(&held)) {
                Some(out) => PickAction::Into(out),
                None => return,
            },
            action => action,
        };
        held.page.query = self.query.get_untracked();
        held.page
            .found
            .clone_from(&self.state.value().found.borrow());
        if let PickAction::Import | PickAction::CopyTemplate(..) | PickAction::Make(..) = action {
            self.withdraw_file();
            held.importing = None;
            held.late = false;
            if held.filter.recent.is_some()
                && let Some(folder) = untrack(|| self.folder(&held))
            {
                held.page.place = Some(folder.map_or(BlockParent::Unfiled, BlockParent::Block));
            }
            if let Some(error) = self.out_of_reach(&held) {
                held.error = Some(error);
                return self.resolve(PickOutcome::Open(Box::new(held)));
            }
        }
        // A kind made of a file asks for the file at once, as an import does, and takes no other.
        let row = match &action {
            PickAction::Make(template, _) => template.file.as_ref().map(|_| tile_key(template)),
            PickAction::CopyTemplate(template, _) => Some(template.to_string()),
            PickAction::Import => Some(IMPORT.to_owned()),
            _ => None,
        };
        if let Some(row) = row {
            let (picker, editor) = (*self, self.editor);
            let ask = self.ask_number();
            let parent = held.import_parent();
            let file = !matches!(action, PickAction::CopyTemplate(..));
            let (asked, name) = match action {
                PickAction::CopyTemplate(template, name) => {
                    let copied = editor.copy_blocks(template, parent);
                    let copied = copied.map(|copied| {
                        copied.map(|copied| copied.map(|(block, kind)| made(block, kind, None)))
                    });
                    (copied, name)
                }
                PickAction::Make(template, name) => (
                    editor.import_blocks(parent, Some(template.block_type)),
                    name,
                ),
                _ => (editor.import_blocks(parent, None), None),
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
            held.importing = Some(Importing {
                ask,
                row,
                place: held.page.place,
                file,
            });
            self.resolve(PickOutcome::Open(Box::new(held)));
            return;
        }
        // A folder is made here, empty, where an import would land, and answered as one is.
        if let PickAction::Make(template, name) = &action
            && made_here(template)
        {
            let (editor, empty) = (self.editor, FolderContent::default());
            let folder = match name {
                Some(name) => {
                    editor.create_block(NewBlock::of(&empty, held.import_parent()).named(name))
                }
                None => editor.create(&empty, held.import_parent()),
            };
            let folder = made(folder, template.block_type, name.clone());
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

    /// Why nothing can be made where the pick puts it: offline, a block goes into a container by
    /// changing the container's content, which this device must hold.
    fn out_of_reach(&self, held: &Pick) -> Option<PickError> {
        let container = match (held.page.place, held.created_parent()) {
            (Some(BlockParent::Block(container)), _) | (_, BlockParent::Block(container)) => {
                container
            }
            _ => return None,
        };
        let info = self.info(container)?;
        info.out_of_reach.then(|| {
            let name = info.name().unwrap_or_else(|| "This folder".to_owned());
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
