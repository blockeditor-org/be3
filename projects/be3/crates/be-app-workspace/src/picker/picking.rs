use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use be_sdk_beui::placer::Placer;
use be_sdk_beui::be_block::Home;
use be_sdk_beui::be_sdk_ui::BlockCatalog;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::sheet_stands_at;
use be_sdk_beui::{
    BlockInfo, BlockList, BlockParent, BlockQuery, ChildState, CreationProgress, DialogAnswer,
    Editor, EditorHost, ImportedBlock, LiveExt, OpenPicker,
};
use uuid::Uuid;

use super::model::{
    Graph, Pick, PickAction, PickError, PickOutcome, PickTree, Tree, TreeRow, made_here,
};
use be_type_workspace::FolderContent;

struct State {
    handles: RefCell<HashMap<Uuid, BlockList>>,
    roots: RefCell<Option<(BlockList, BlockList)>>,
    trees: RefCell<HashMap<PickTree, HashMap<BlockQuery, BlockList>>>,
    next_ask: Cell<u64>,
    /// Whether the menu has opened: its first place's name was known.
    named: Cell<bool>,
}

#[derive(Clone, Copy)]
pub struct Picker {
    state: Stored<State>,
    editor: Editor,
    held: Signal<Option<Pick>>,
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
                handles: RefCell::new(HashMap::new()),
                roots: RefCell::new(None),
                trees: RefCell::new(HashMap::new()),
                next_ask: Cell::new(0),
                named: Cell::new(false),
            }),
            editor,
            held: create_signal(Some(Pick::new(request))),
            sheet,
        }
    }

    pub(crate) fn editor(&self) -> Editor {
        self.editor
    }

    pub(crate) fn host(&self) -> EditorHost {
        self.editor.host()
    }

    pub(crate) fn dialog(&self) -> Dialog {
        Placer::of(self.host())
    }

    pub(crate) fn pick(&self) -> Option<Pick> {
        self.held.get()
    }

    pub(crate) fn held(&self) -> Memo<Option<Pick>> {
        let held = self.held;
        create_memo(move || held.get())
    }

    /// Whether the menu shows: once the place it adds to has a name to show, so it opens drawn
    /// whole.
    pub(crate) fn menu_open(&self) -> Memo<bool> {
        let picker = *self;
        create_memo(move || {
            let held = picker.held.get();
            held.is_some_and(|held| held.menu_open() && picker.named(held.place))
        })
    }

    fn named(&self, place: Option<BlockParent>) -> bool {
        let state = self.state.value();
        if let Some(id) = place.and_then(BlockParent::block)
            && !state.named.get()
        {
            let answered = !matches!(self.watched(id), Err(Pending::Loading))
                || self.editor.blocks().info(id).get().is_some();
            state.named.set(answered);
            return state.named.get();
        }
        true
    }

    pub(crate) fn types(&self) -> Rc<BlockCatalog> {
        self.editor.block_types().get()
    }

    pub(crate) fn info(&self, id: Uuid) -> Option<BlockInfo> {
        self.watched(id)
            .ok()
            .and_then(|list| list.into_iter().next())
            .or_else(|| self.editor.blocks().info(id).get())
    }

    fn watched(&self, id: Uuid) -> Ready<Vec<BlockInfo>> {
        let blocks = self.editor.blocks();
        let inner = self.state.value();
        let mut handles = inner.handles.borrow_mut();
        let list = handles
            .entry(id)
            .or_insert_with(|| blocks.blocks(BlockQuery::Block(id)));
        list.get()
    }

    fn top(&self) -> (Vec<BlockInfo>, Vec<BlockInfo>) {
        let blocks = self.editor.blocks();
        let inner = self.state.value();
        let mut held = inner.roots.borrow_mut();
        let (roots, shared) = held.get_or_insert_with(|| {
            (
                blocks.blocks(BlockQuery::Roots),
                blocks.blocks(BlockQuery::Shared),
            )
        });
        (
            roots.get().unwrap_or_default(),
            shared.get().unwrap_or_default(),
        )
    }

    fn my_files(&self) -> Option<Uuid> {
        let host = self.host();
        let mine = be_sdk_beui::be_block::my_files(host.organization_id(), host.account_id());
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

    fn graph(&self, tree: PickTree) -> Graph {
        let (roots, shared) = self.top();
        let inner = self.state.value();
        let trees = inner.trees.borrow();
        let lists = trees.get(&tree);
        let mut blocks: HashMap<Uuid, BlockInfo> = HashMap::new();
        for block in lists
            .into_iter()
            .flat_map(HashMap::values)
            .flat_map(|list| list.get().unwrap_or_default())
            .chain(roots.iter().cloned())
            .chain(shared.iter().cloned())
        {
            blocks.insert(block.id, block);
        }
        let listed = lists
            .into_iter()
            .flat_map(HashMap::iter)
            .filter_map(|(query, list)| match query {
                BlockQuery::Children(id) if list.get().is_ok() => Some(*id),
                _ => None,
            })
            .collect();
        Graph {
            organization: self.host().organization_id(),
            account: self.host().account_id(),
            roots,
            shared,
            blocks,
            listed,
        }
    }

    fn hold(&self, tree: PickTree, wants: &[BlockQuery]) -> bool {
        let blocks = self.editor.blocks();
        let inner = self.state.value();
        let mut trees = inner.trees.borrow_mut();
        let lists = trees.entry(tree).or_default();
        let before = lists.len();
        lists.retain(|query, _| wants.contains(query));
        let mut changed = lists.len() != before;
        for query in wants {
            if !lists.contains_key(query) {
                lists.insert(*query, blocks.blocks(*query));
                changed = true;
            }
        }
        changed
    }

    pub(crate) fn tree(&self, tree: PickTree, rows: impl Fn(&Graph) -> Tree) -> Vec<TreeRow> {
        let mut built = rows(&self.graph(tree));
        for _ in 0..8 {
            if !self.hold(tree, &built.wants) {
                break;
            }
            built = rows(&self.graph(tree));
        }
        built.rows
    }

    fn ask_number(&self) -> u64 {
        let state = self.state.value();
        state.next_ask.set(state.next_ask.get() + 1);
        state.next_ask.get()
    }

    pub(crate) fn act(&self, action: PickAction) {
        let Some(mut held) = self.held.get_untracked() else {
            return;
        };
        if let PickAction::Import | PickAction::CopyTemplate(_) = action {
            if held.importing.is_none() {
                let ask = self.ask_number();
                let picker = *self;
                let parent = held.import_parent();
                // A file brings its name; a copy of a template is new, and asks for one.
                let asked = match action {
                    PickAction::CopyTemplate(template) => {
                        let copied = self.host().copy_blocks(template, parent);
                        copied.map(|copied| {
                            copied.map(|copied| copied.map(|(block, kind)| unnamed(block, kind)))
                        })
                    }
                    _ => self.host().import_blocks(parent),
                };
                self.editor.then(asked, move |imported| {
                    if let Some(held) = picker.held.get_untracked()
                        && held.importing == Some(ask)
                    {
                        picker.resolve(held.imported(imported));
                    }
                });
                held.importing = Some(ask);
                self.resolve(PickOutcome::Open(Box::new(held)));
            }
            return;
        }
        if let PickAction::Make(_) = action
            && let Some(error) = self.out_of_reach(&held)
        {
            held.error = Some(error);
            return self.resolve(PickOutcome::Open(Box::new(held)));
        }
        // A folder is made here, empty, where an import would land, and answered as one is.
        if let PickAction::Make(template) = &action
            && made_here(template)
        {
            let made = self
                .editor
                .blocks()
                .create(&FolderContent::default(), held.import_parent());
            return self.resolve(held.imported(Ok(Some(unnamed(made, template.block_type)))));
        }
        match held.act(action) {
            PickOutcome::Open(mut held) => {
                self.send_commit(&mut held);
                self.resolve(PickOutcome::Open(held));
            }
            answered => self.resolve(answered),
        }
    }

    /// Why nothing can be made where the pick puts it: offline, a block goes into a container by
    /// changing the container's content, which this device must hold.
    fn out_of_reach(&self, held: &Pick) -> Option<PickError> {
        let container = match (held.place, held.created_parent()) {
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

    fn send_commit(&self, held: &mut Pick) {
        let parent = held.created_parent();
        if let Some(creating) = &mut held.creating
            && let Some(child) = creating.child
            && creating.committed
            && !creating.sent
        {
            creating.sent = true;
            self.dialog().commit_child(child, parent, None);
        }
    }

    pub(crate) fn creation_state(&self, state: &ChildState) {
        let Some(mut held) = self.held.get_untracked() else {
            return;
        };
        if let Some(creating) = &mut held.creating {
            creating.child = state.child;
            creating.height = state.said.intrinsic.map(|size| size.y.max(1.0));
        }
        let held = match state.answer {
            Some(DialogAnswer::Dismissed) => {
                return self.act(PickAction::CancelCreation);
            }
            Some(DialogAnswer::Accepted) => match held.act(PickAction::Create) {
                PickOutcome::Open(held) => *held,
                answered => return self.resolve(answered),
            },
            None => held,
        };
        let mut held = held;
        self.send_commit(&mut held);
        // One with a dialog shows itself that its app stopped; this one is out of sight.
        let stopped = state.error.clone().filter(|_| {
            let creating = held.creating.as_ref();
            creating.is_some_and(|creating| !creating.template.dialog)
        });
        match (&state.creation, stopped) {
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
                self.held.set(None);
                self.state.value().trees.borrow_mut().clear();
                if let (Ok(Some(_)), Some((block, block_type, container))) = (&answer, into) {
                    self.host().place_block(
                        block,
                        block_type,
                        BlockParent::Block(container),
                        false,
                    );
                }
                self.dialog().answer_pick(answer);
            }
        }
    }
}

fn unnamed(block: Uuid, block_type: Uuid) -> ImportedBlock {
    ImportedBlock {
        block_id: block,
        block_type,
        name: None,
    }
}
