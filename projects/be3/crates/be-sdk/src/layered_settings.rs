use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use be_block_content::be_block_model::{Document, ObjectId};
use be_block_content::{
    BlockContent, Layered, Layers, LiveEdit, Setting, SettingsLayer, settings_changed_by_newer,
};
use uuid::Uuid;

use crate::EditorCore;
use crate::root_settings::{RootSetting, SettingsGraph, awaited};
use crate::state::{Callbacks, Subscription};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingsTarget {
    ThisDevice,
    Block(Uuid),
}

impl SettingsTarget {
    pub fn choose(page: bool, block: Uuid, layers: &Layers) -> Self {
        match page && layers.every_device != Some(block) {
            true => Self::Block(block),
            false => Self::ThisDevice,
        }
    }
}

/// Why a write to a settings layer was not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unwritten {
    /// What it reads hasn't loaded yet (the account's settings, the layer's block): try again
    /// once it has, as a reading of them wakes an effect.
    NotLoaded,
    /// Some of the account's settings don't open now and may hold the layer, so none is made
    /// (`root_settings::awaited`).
    Unopened,
    /// A newer build changed the layer, so the write would never show; what the person is told
    /// of it.
    Newer(String),
}

impl fmt::Display for Unwritten {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotLoaded => "Your settings have not loaded yet.",
            Self::Unopened => "Some of your settings can't be opened now, so this wasn't changed.",
            Self::Newer(why) => why,
        })
    }
}

pub struct SettingsLayers<R> {
    core: EditorCore,
    blocks: RefCell<RootSetting<Document<R>>>,
}

impl<R> SettingsLayers<R>
where
    R: Layered + 'static,
    Document<R>: LiveEdit<Op = be_block_content::Edit> + BlockContent + Clone + Default,
{
    pub fn new(core: EditorCore) -> Self {
        let blocks = match R::VISIBILITY.owner_only() {
            true => RootSetting::owner_only(),
            false => RootSetting::default(),
        };
        Self {
            core,
            blocks: RefCell::new(blocks),
        }
    }

    pub fn layer_blocks(&self, graph: &dyn SettingsGraph) -> Layers {
        let client = self.core.host().client_id();
        self.blocks.borrow().layer_blocks(graph, client)
    }

    pub fn ensure(
        &self,
        graph: &dyn SettingsGraph,
        layer: SettingsLayer,
    ) -> Result<Uuid, Unwritten> {
        match self.layer_blocks(graph).block(layer) {
            Some(block) => Ok(block),
            None => self.create(graph, layer, Document::new(&R::default())),
        }
    }

    pub fn create(
        &self,
        graph: &dyn SettingsGraph,
        layer: SettingsLayer,
        content: Document<R>,
    ) -> Result<Uuid, Unwritten> {
        let client = self.core.host().client_id();
        let mut blocks = self.blocks.take();
        let block = blocks.create_layer(graph, client, layer, content);
        self.blocks.replace(blocks);
        block.ok_or_else(|| match awaited(graph) {
            Some(_) => Unwritten::Unopened,
            None => Unwritten::NotLoaded,
        })
    }

    /// Sets `setting` in `layer` (`write_all`).
    pub fn write<V: Clone + 'static>(
        &self,
        graph: &dyn SettingsGraph,
        layer: SettingsLayer,
        setting: &Setting<R, V>,
        value: Option<V>,
    ) -> Result<(), Unwritten> {
        let setting = setting.clone();
        let edit: KeptEdit<R> = Rc::new(move |own: &R| setting.set(own, value.clone()));
        self.write_all(graph, layer, &[edit])
    }

    /// Applies `edits` to the kind's block in `layer`, making the block (and the account's
    /// `Settings` with it) when there is none.
    pub fn write_all(
        &self,
        graph: &dyn SettingsGraph,
        layer: SettingsLayer,
        edits: &[KeptEdit<R>],
    ) -> Result<(), Unwritten> {
        let layers = self.layer_blocks(graph);
        if let Some(block) = layers.block(layer) {
            return self.edit_block(block, edits);
        }
        let mut content = Document::new(&R::default());
        for edit in edits {
            let made = edit(&content.root());
            content.apply(&made);
        }
        match (self.create(graph, layer, content), layers.top()) {
            (Err(Unwritten::NotLoaded), Some(block)) => self.edit_block(block, edits),
            (made, _) => made.map(|_| ()),
        }
    }

    fn edit_block(&self, block: Uuid, edits: &[KeptEdit<R>]) -> Result<(), Unwritten> {
        let content = self.core.content_of::<Document<R>>(block);
        for edit in edits {
            let own = content.read(|content| match content.is_locked(ObjectId::ROOT) {
                true => Err(Unwritten::Newer(settings_changed_by_newer::<R>())),
                false => Ok(content.root()),
            });
            content.operate(edit(&own.map_err(|_| Unwritten::NotLoaded)??));
        }
        Ok(())
    }

    /// Sets `setting` in `block`.
    pub fn write_block<V: Clone + 'static>(
        &self,
        block: Uuid,
        setting: &Setting<R, V>,
        value: Option<V>,
    ) -> Result<(), Unwritten> {
        let setting = setting.clone();
        self.edit_block(
            block,
            &[Rc::new(move |own| setting.set(own, value.clone()))],
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsAnswer {
    KeepOnThisDevice,
    Undo,
}

pub type KeptEdit<R> = Rc<dyn Fn(&R) -> be_block_content::Edit>;

struct SettingsChange<R> {
    key: String,
    name: String,
    undo: Rc<dyn Fn()>,
    here: KeptEdit<R>,
}

pub struct SettingsChangeLog<R> {
    changes: RefCell<Vec<SettingsChange<R>>>,
    round: Cell<u64>,
    changed: Callbacks<(), dyn Fn()>,
}

impl<R> Default for SettingsChangeLog<R> {
    fn default() -> Self {
        Self {
            changes: RefCell::default(),
            round: Cell::default(),
            changed: Callbacks::default(),
        }
    }
}

impl<R> SettingsChangeLog<R> {
    pub fn on_change(&self, run: impl Fn() + 'static) -> Subscription {
        self.changed.add((), Rc::new(run))
    }

    fn changed(&self) {
        for run in self.changed.all() {
            run();
        }
    }

    pub fn noted(&self, key: &str) -> bool {
        self.changes
            .borrow()
            .iter()
            .any(|changed| changed.key == key)
    }

    pub fn note(
        &self,
        key: &str,
        name: &str,
        undo: impl Fn() + 'static,
        here: impl Fn(&R) -> be_block_content::Edit + 'static,
    ) {
        if self.noted(key) {
            return;
        }
        self.changes.borrow_mut().push(SettingsChange {
            key: key.to_owned(),
            name: name.to_owned(),
            undo: Rc::new(undo),
            here: Rc::new(here),
        });
        self.changed();
    }

    pub fn round(&self) -> u64 {
        self.round.get()
    }

    pub fn message(&self) -> Option<String> {
        let mut names: Vec<String> = Vec::new();
        for changed in self.changes.borrow().iter() {
            if !names.contains(&changed.name) {
                names.push(changed.name.clone());
            }
        }
        changes_message(&names)
    }

    pub fn dismiss(&self) {
        self.changes.borrow_mut().clear();
        self.round.set(self.round.get() + 1);
        self.changed();
    }

    pub fn answer(&self, answer: SettingsAnswer, keep_here: impl FnOnce(&[KeptEdit<R>])) {
        let answered = std::mem::take(&mut *self.changes.borrow_mut());
        self.round.set(self.round.get() + 1);
        self.changed();
        if answer == SettingsAnswer::KeepOnThisDevice {
            let kept: Vec<KeptEdit<R>> = answered
                .iter()
                .map(|changed| Rc::clone(&changed.here))
                .collect();
            keep_here(&kept);
        }
        for changed in answered {
            (changed.undo)();
        }
    }
}

fn changes_message(names: &[String]) -> Option<String> {
    let lower = |name: &String| {
        let mut chars = name.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_lowercase().chain(chars).collect()
        })
    };
    let listed = match names {
        [] => return None,
        [one] => return Some(format!("{one} now applies on your devices")),
        [first, second] => format!("{first} and {}", lower(second)),
        [first, second, rest @ ..] => {
            format!("{first}, {} and {} more", lower(second), rest.len())
        }
    };
    Some(format!("{listed} now apply on your devices"))
}
