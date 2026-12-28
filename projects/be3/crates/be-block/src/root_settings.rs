//! The rules every reader of an account's settings follows, in be-host and in apps alike
//! (projects/be3/guides/settings.md): the settings blocks the account authored at the root, sorted and
//! merged, made once when there are none, and a kind's every-device and this-device layers
//! under them. Each reader implements `SettingsGraph` over what it reads blocks through.

use be_block_content::{BlockContent, Edit, Root, SettingsLayer};
use be_block_graph::BlockParent;
use uuid::Uuid;

use crate::SettingsContent;
use crate::settings::{Settings, SettingsProfile};

/// Why settings are not waited for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unopened {
    /// They don't open here as they are: of a newer build, damaged, or not on this device while
    /// their server is out of reach.
    ForNow,
    /// Part of them is nowhere to be found any more.
    ForGood,
}

/// What the person is told as a block their settings name is made anew, what it held being gone
/// (`SettingsGraph::gone`).
pub const SETTINGS_LOST: &str = "Some of your earlier settings were lost, so they start over.";

pub trait SettingsGraph {
    /// The blocks at the root with their types and authors, or `None` until the roots have
    /// been listed. The rules read only the `Settings` among them, so a reader may leave the
    /// rest out.
    fn roots(&self) -> Option<Vec<(Uuid, Uuid, Uuid)>>;
    fn account(&self) -> Uuid;
    fn settings(&self, block: Uuid) -> Option<Settings>;
    /// Whether the settings `block` don't open rather than having yet to.
    fn unopened(&self, block: Uuid) -> Option<Unopened>;
    /// Whether `block`, which the settings name, is known to be nowhere to be found any more, in
    /// part or whole: it is read as if they named none, and made anew once it is written.
    fn gone(&self, block: Uuid) -> bool;
    /// Tells the person that something was lost, as a failure is told.
    fn report(&self, message: &'static str);
    fn settings_profile(&self, block: Uuid) -> Option<SettingsProfile>;
    /// Makes `block` at `parent`, the root or a block; `owner_only` makes one only this
    /// account reads (`KindVisibility::Owner`).
    fn create(
        &self,
        block: Uuid,
        block_type: Uuid,
        content: be_lib_parts::WrittenContent,
        parent: BlockParent,
        owner_only: bool,
    ) -> Uuid;
    fn edit_settings(&self, block: Uuid, edit: Edit);
    fn edit_settings_profile(&self, block: Uuid, edit: Edit);
    /// Whether the roots have been listed, so settings the account authored would be among
    /// them and it may be given its first. A reader that keeps what it read of the roots drops
    /// what it read before this listing, so `roots` reads them from it. It may be asked more
    /// than once, so it is cheap.
    fn listed(&self) -> bool {
        self.roots().is_some()
    }
}

pub fn own_settings_blocks(graph: &dyn SettingsGraph) -> Option<Vec<Uuid>> {
    let account = graph.account();
    let mut blocks: Vec<Uuid> = graph
        .roots()?
        .into_iter()
        .filter(|(_, block_type, author)| {
            *block_type == Settings::CONTENT_TYPE && *author == account
        })
        .map(|(id, _, _)| id)
        .collect();
    blocks.sort_unstable();
    Some(blocks)
}

/// Whether the account authored the settings `block`, or `None` until the roots have been listed.
pub fn is_own_settings(graph: &dyn SettingsGraph, block: Uuid) -> Option<bool> {
    own_settings_blocks(graph).map(|blocks| blocks.contains(&block))
}

/// The first of the account's settings blocks that doesn't open now and may later. It may name
/// what the others don't, so nothing they lack is made while there is one.
pub fn awaited(graph: &dyn SettingsGraph) -> Option<Uuid> {
    let mut blocks = own_settings_blocks(graph)?.into_iter();
    blocks.find(|block| graph.unopened(*block) == Some(Unopened::ForNow))
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeldSettings {
    pub block: Uuid,
    pub settings: Settings,
}

#[derive(Default)]
pub struct RootSettings {
    created: Option<Uuid>,
}

impl RootSettings {
    /// The account's settings, once each of its blocks loaded that opens: one that doesn't says
    /// nothing until it does.
    pub fn read(&self, graph: &dyn SettingsGraph) -> Option<HeldSettings> {
        let mut blocks = own_settings_blocks(graph)?;
        blocks.retain(|block| graph.unopened(*block).is_none());
        if blocks.is_empty() {
            blocks.extend(self.created);
        }
        let held: Vec<Settings> = blocks
            .iter()
            .map(|block| graph.settings(*block))
            .collect::<Option<_>>()?;
        Some(HeldSettings {
            block: *blocks.first()?,
            settings: Settings::merged(held),
        })
    }

    /// The block the account's settings are written to: the first that opens, or else the first
    /// that still may.
    pub fn find(&self, graph: &dyn SettingsGraph) -> Option<Uuid> {
        let blocks = own_settings_blocks(graph)?;
        let first = |unopened: Option<Unopened>| {
            let mut blocks = blocks.iter().copied();
            blocks.find(|block| graph.unopened(*block) == unopened)
        };
        first(None).or(self.created).or_else(|| awaited(graph))
    }

    pub fn ensure(&mut self, graph: &dyn SettingsGraph) -> Option<Uuid> {
        self.ensure_with(graph, SettingsContent::default())
            .map(|(block, _)| block)
    }

    /// The account's `Settings` block, made with `content` when it has none but ones gone for
    /// good (`Unopened::ForGood`), and whether it
    /// was made here: a block just made can't be read back yet, so whatever it should hold
    /// goes in `content` rather than in an edit after it.
    pub fn ensure_with(
        &mut self,
        graph: &dyn SettingsGraph,
        content: SettingsContent,
    ) -> Option<(Uuid, bool)> {
        if let Some(block) = self.find(graph) {
            return Some((block, false));
        }
        if !graph.listed() {
            return None;
        }
        // What was read before the listing may have missed the account's settings: look again
        // in it before making a second beside them.
        if let Some(block) = self.find(graph) {
            return Some((block, false));
        }
        let block = Uuid::now_v7();
        graph.create(
            block,
            SettingsContent::CONTENT_TYPE,
            content.written(),
            BlockParent::Root,
            false,
        );
        self.created = Some(block);
        Some((block, true))
    }
}

pub use be_block_content::Layers;

/// The blocks that hold `kind` for the account: the every-device one `settings` names, and
/// the this-device one in `profile`, the profile this device reads by (most readers
/// `settings.profile(client)`; be-host the one the person just chose or it just made, too).
pub fn layers(
    graph: &dyn SettingsGraph,
    settings: &Settings,
    kind: Uuid,
    profile: Option<Uuid>,
) -> Layers {
    let Layers {
        every_device,
        this_device,
    } = named(graph, settings, kind, profile);
    let there = |block: &Uuid| !graph.gone(*block);
    Layers {
        every_device: every_device.filter(there),
        this_device: this_device.filter(there),
    }
}

/// `layers` with those that are gone.
fn named(
    graph: &dyn SettingsGraph,
    settings: &Settings,
    kind: Uuid,
    profile: Option<Uuid>,
) -> Layers {
    let profile = profile.and_then(|profile| graph.settings_profile(profile));
    settings.layers(kind, profile.as_ref())
}

/// Every block the settings of the account on the device `client` are read from, with its type: its
/// settings, their profiles for the device, and each kind's layers. A block is named by one before
/// it, so whoever holds them all at once need not read one to learn of the next. Those not read
/// yet are left out with what they name.
pub fn read_from(graph: &dyn SettingsGraph, client: Uuid) -> Vec<(Uuid, Uuid)> {
    let mut found = Vec::new();
    for block in own_settings_blocks(graph).unwrap_or_default() {
        found.push((block, Settings::CONTENT_TYPE));
        let Some(settings) = graph.settings(block) else {
            continue;
        };
        found.extend(settings.kinds.iter().map(|(kind, block)| (block.0, *kind)));
        let Some(profile) = settings.profile(client) else {
            continue;
        };
        found.push((profile, SettingsProfile::CONTENT_TYPE));
        if let Some(profile) = graph.settings_profile(profile) {
            found.extend(profile.kinds.iter().map(|(kind, block)| (block.0, *kind)));
        }
    }
    found
}

pub struct RootSetting<C> {
    settings: RootSettings,
    created: Option<Uuid>,
    created_here: Option<Uuid>,
    block: Option<Uuid>,
    owner_only: bool,
    content: std::marker::PhantomData<C>,
}

impl<C> Default for RootSetting<C> {
    fn default() -> Self {
        Self {
            settings: RootSettings::default(),
            created: None,
            created_here: None,
            block: None,
            owner_only: false,
            content: std::marker::PhantomData,
        }
    }
}

impl<C> RootSetting<C> {
    /// A kind whose blocks only this account reads (`KindVisibility::Owner`).
    pub fn owner_only() -> Self {
        Self {
            owner_only: true,
            ..Self::default()
        }
    }
}

impl<C: BlockContent + Default> RootSetting<C> {
    pub fn block(&self) -> Option<Uuid> {
        self.block
    }

    pub fn layers(&self, graph: &dyn SettingsGraph, client: Uuid) -> Option<Layers> {
        let held = self.settings.read(graph)?;
        Some(layers(
            graph,
            &held.settings,
            C::CONTENT_TYPE,
            held.settings.profile(client),
        ))
    }

    pub fn find(&mut self, graph: &dyn SettingsGraph, client: Uuid) -> Option<Uuid> {
        self.block = self
            .layers(graph, client)
            .and_then(Layers::top)
            .or(self.created);
        self.block
    }

    pub fn ensure(&mut self, graph: &dyn SettingsGraph, client: Uuid) -> Option<Uuid> {
        if self.find(graph, client).is_some() {
            return self.block;
        }
        let block = self.create_layer(graph, client, SettingsLayer::EveryDevice, C::default())?;
        self.block = Some(block);
        self.block
    }

    pub fn layer_blocks(&self, graph: &dyn SettingsGraph, client: Uuid) -> Layers {
        let layers = self.layers(graph, client).unwrap_or_default();
        Layers {
            every_device: layers.every_device.or(self.created),
            this_device: layers.this_device.or(self.created_here),
        }
    }

    /// Whether the block the settings name for `layer` is gone, so what it held is lost.
    fn lost(&self, graph: &dyn SettingsGraph, client: Uuid, layer: SettingsLayer) -> bool {
        let Some(HeldSettings { settings, .. }) = self.settings.read(graph) else {
            return false;
        };
        let named = named(graph, &settings, C::CONTENT_TYPE, settings.profile(client));
        named.block(layer).is_some_and(|block| graph.gone(block))
    }

    /// Makes the block of `layer`, which the settings name from then on, and tells the person if
    /// it takes the place of one that is gone (`SETTINGS_LOST`).
    pub fn create_layer(
        &mut self,
        graph: &dyn SettingsGraph,
        client: Uuid,
        layer: SettingsLayer,
        content: C,
    ) -> Option<Uuid> {
        if awaited(graph).is_some() {
            return None;
        }
        let lost = self.lost(graph, client, layer);
        let block = Uuid::now_v7();
        let set_kind = Settings::set_kind(C::CONTENT_TYPE, block);
        let (parent, named) = match layer {
            SettingsLayer::EveryDevice => {
                let mut made = SettingsContent::default();
                made.apply(&set_kind);
                let (settings, created) = self.settings.ensure_with(graph, made)?;
                if !created {
                    graph.settings(settings)?;
                }
                (settings, created)
            }
            SettingsLayer::ThisDevice => {
                let settings = self.settings.ensure(graph)?;
                graph.settings(settings)?;
                let profile = self.settings.read(graph)?.settings.profile(client)?;
                graph.settings_profile(profile)?;
                (profile, false)
            }
        };
        // Made before it is named, so that no other device hears of a block that isn't there yet,
        // and makes another in its place.
        graph.create(
            block,
            C::CONTENT_TYPE,
            content.written(),
            BlockParent::Block(parent),
            self.owner_only,
        );
        match layer {
            SettingsLayer::EveryDevice => {
                if !named {
                    graph.edit_settings(parent, set_kind);
                }
                self.created = Some(block);
            }
            SettingsLayer::ThisDevice => {
                let set_kind = SettingsProfile::set_kind(C::CONTENT_TYPE, block);
                graph.edit_settings_profile(parent, set_kind);
                self.created_here = Some(block);
            }
        }
        if lost {
            graph.report(SETTINGS_LOST);
        }
        Some(block)
    }
}

#[cfg(test)]
mod tests;
