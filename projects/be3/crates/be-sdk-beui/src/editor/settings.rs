use be_lib_stable_hash::HashMap;
use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::rc::Rc;

use be_block::{
    ANYONE_INSIDE, EDIT_KINDS, Resolution, ResolutionLayers, Settings, SettingsContent,
    SettingsProfile, SettingsProfileContent, TAGGED, Tag, TagColor, TagContent, Tags, TagsContent,
    WORKSPACE_TYPE, edit_kind_key, workspace_settings::retagged,
};
use be_block_content::be_block_model::{BlockRef, Document};
use be_block_content::{BlockContent, Follows, KindVisibility, Layered, LiveEdit, Root, SETTINGS};
use be_sdk_api::AccessLevel;
use beui::reactive::*;
use uuid::Uuid;

use super::state;
use crate::EditorExt;
use crate::root_settings::{RootSetting, RootSettings, SettingsGraph, layers};
use crate::{BlockList, BlockParent, BlockQuery, Editor, LiveExt, NewBlock};
use be_sdk::toolkit::Toolkit;

const MAX_DEPTH: usize = 256;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OrganizationLayers {
    pub policy: Option<Uuid>,
    pub default: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SetKind {
    pub owner: Uuid,
    pub settings: Uuid,
    pub block: Uuid,
}

pub type KindsAbove = BTreeMap<Uuid, SetKind>;

#[derive(Default)]
pub(super) struct SettingsCache {
    walks: HashMap<Uuid, [BlockList; 3]>,
    held: HashMap<Uuid, BlockList>,
    kinds: HashMap<Uuid, Memo<KindsAbove>>,
    resolved: HashMap<(Uuid, TypeId), Box<dyn Any>>,
    created: HashMap<Uuid, Uuid>,
    created_kinds: HashMap<(Uuid, Uuid), Uuid>,
    organization: Option<BlockList>,
}

/// What a block is set to, the settings of its account, organization and folders laid over each
/// other, and its tags.
pub trait SettingsExt {
    /// The account's settings, as this editor reads them: what `RootSettings` finds and makes the
    /// account's through.
    fn settings_graph(&self) -> Rc<dyn SettingsGraph>;

    fn organization_settings(&self) -> Option<Uuid>;

    fn organization_layers(&self, kind: Uuid) -> OrganizationLayers;

    fn settings_block(&self, owner: Uuid) -> Option<Uuid>;

    fn settings_owner(&self, settings: Uuid) -> Option<Uuid>;

    fn edit_kind(&self, owner: Uuid, kind: Uuid) -> Option<Uuid>;

    fn workspace_of(&self, block: Uuid) -> Option<Uuid>;

    fn kinds_above(&self, block: Uuid) -> Memo<KindsAbove>;

    fn nearest_settings(&self, block: Uuid, kind: Uuid) -> Memo<Option<SetKind>>;

    fn resolved_settings<R>(&self, block: Uuid) -> Memo<Resolution<R>>
    where
        R: Layered + PartialEq + 'static,
        Document<R>: LiveEdit + Clone + Default;

    fn effective_settings<R>(&self) -> Memo<R>
    where
        R: Layered + PartialEq + 'static,
        Document<R>: LiveEdit + Clone + Default;

    fn inherited_settings<R>(&self) -> Memo<R>
    where
        R: Layered + PartialEq + 'static,
        Document<R>: LiveEdit + Clone + Default;

    fn ensure_settings_block(&self, owner: Uuid) -> Option<Uuid>;

    fn ensure_block_kind<R>(&self, owner: Uuid, content: Document<R>) -> Option<Uuid>
    where
        R: Layered + 'static,
        Document<R>: BlockContent;

    fn change_block_kind<R>(&self, owner: Uuid, edit: be_block_content::Edit) -> Option<Uuid>
    where
        R: Layered + 'static,
        Document<R>: BlockContent + LiveEdit<Op = be_block_content::Edit> + Clone + Default;

    fn clear_block_kind(&self, settings: Uuid, kind: Uuid);

    fn available_tags(&self, block: Uuid) -> Memo<Vec<Uuid>>;

    fn set_tagged(&self, block: Uuid, tag: Uuid, on: bool);

    fn workspace_tags(&self, block: Uuid) -> Option<Uuid>;

    fn personal_tags(&self) -> Option<Uuid>;

    fn add_tag(&self, tags: Uuid, name: &str, color: TagColor) -> Uuid;

    fn remove_tag(&self, tags: Uuid, tag: Uuid);
}

impl SettingsExt for Editor {
    fn settings_graph(&self) -> Rc<dyn SettingsGraph> {
        state(*self)
    }

    fn organization_settings(&self) -> Option<Uuid> {
        let settings = be_block::organization_settings(self.organization_id());
        let state = state(*self);
        if state.settings.borrow().organization.is_none() {
            let listed = state
                .shared
                .run(|| self.blocks(BlockQuery::Block(settings)));
            state.settings.borrow_mut().organization = Some(listed);
        }
        self.info(settings)
            .get()
            .filter(|info| info.access.can_view())
            .map(|_| settings)
    }

    fn organization_layers(&self, kind: Uuid) -> OrganizationLayers {
        let Some(settings) = self.organization_settings() else {
            return OrganizationLayers::default();
        };
        self.content_signal::<SettingsContent>(settings)
            .read(|content| {
                let root = content.root();
                OrganizationLayers {
                    policy: root.policy(kind),
                    default: root.kind(kind),
                }
            })
            .unwrap_or_default()
    }

    fn settings_block(&self, owner: Uuid) -> Option<Uuid> {
        self.info(owner)
            .get()
            .and_then(|info| info.metadata.get(&SETTINGS))
            .map(|found| found.0)
            .or_else(|| state(*self).settings.borrow().created.get(&owner).copied())
    }

    fn settings_owner(&self, settings: Uuid) -> Option<Uuid> {
        let info = self.info(settings).get()?;
        match (info.block_type == Settings::CONTENT_TYPE, info.parent) {
            (true, Some(BlockParent::Block(owner))) => Some(owner),
            _ => None,
        }
    }

    fn edit_kind(&self, owner: Uuid, kind: Uuid) -> Option<Uuid> {
        self.info(owner)
            .get()
            .and_then(|info| info.metadata.get(&edit_kind_key(kind)))
            .map(|found| found.0)
            .or_else(|| {
                state(*self)
                    .settings
                    .borrow()
                    .created_kinds
                    .get(&(owner, kind))
                    .copied()
            })
    }

    fn workspace_of(&self, block: Uuid) -> Option<Uuid> {
        let mut current = block;
        let mut outermost = None;
        for _ in 0..MAX_DEPTH {
            let Some(info) = self
                .info(current)
                .get()
                .filter(|info| info.access.can_view())
            else {
                break;
            };
            if info.block_type == WORKSPACE_TYPE {
                return Some(current);
            }
            outermost = Some(current);
            let Some(BlockParent::Block(parent)) = info.parent else {
                break;
            };
            current = parent;
        }
        outermost
    }

    fn kinds_above(&self, block: Uuid) -> Memo<KindsAbove> {
        let editor = *self;
        if let Some(found) = state(editor).settings.borrow().kinds.get(&block) {
            return *found;
        }
        let state = state(editor);
        let memo = state.shared.run(|| {
            let lists = [
                editor.blocks(BlockQuery::Block(block)),
                editor.blocks(BlockQuery::Parents(block)),
                editor.blocks(BlockQuery::OpenSettings(block)),
            ];
            state.settings.borrow_mut().walks.insert(block, lists);
            create_memo(move || walk(editor, block))
        });
        state.settings.borrow_mut().kinds.insert(block, memo);
        memo
    }

    fn nearest_settings(&self, block: Uuid, kind: Uuid) -> Memo<Option<SetKind>> {
        let editor = *self;
        let kinds = editor.kinds_above(block);
        create_memo(move || kinds.with(|kinds| kinds.get(&kind).copied()))
    }

    fn resolved_settings<R>(&self, block: Uuid) -> Memo<Resolution<R>>
    where
        R: Layered + PartialEq + 'static,
        Document<R>: LiveEdit + Clone + Default,
    {
        let editor = *self;
        let key = (block, TypeId::of::<R>());
        if let Some(found) = state(editor)
            .settings
            .borrow()
            .resolved
            .get(&key)
            .and_then(|found| found.downcast_ref::<Memo<Resolution<R>>>())
        {
            return *found;
        }
        hold_settings::<R>(editor);
        let kinds = match R::FOLLOWS {
            Follows::Block => Some(editor.kinds_above(block)),
            Follows::Viewer => None,
        };
        let kept = state(editor);
        let memo = kept.shared.run(|| {
            create_memo(move || {
                let read = |block: Option<Uuid>| -> Option<R> {
                    let block = block?;
                    editor
                        .content_signal::<Document<R>>(block)
                        .read(|content| content.root())
                        .ok()
                };
                let client = editor.client_id();
                let own = RootSettings::default()
                    .read(&*state(editor))
                    .map(|held| {
                        layers(
                            &*state(editor),
                            &held.settings,
                            R::CONTENT_TYPE,
                            held.settings.profile(client),
                        )
                    })
                    .unwrap_or_default();
                let organization = editor.organization_layers(R::CONTENT_TYPE);
                let set = kinds
                    .and_then(|kinds| kinds.with(|kinds| kinds.get(&R::CONTENT_TYPE).copied()));
                Resolution::resolve(ResolutionLayers {
                    organization_policy: read(organization.policy),
                    organization_default: read(organization.default),
                    block: set.and_then(|set| Some((set.owner, read(Some(set.block))?))),
                    every_device: read(own.every_device),
                    this_device: read(own.this_device),
                })
            })
        });
        kept.settings
            .borrow_mut()
            .resolved
            .insert(key, Box::new(memo));
        memo
    }

    fn effective_settings<R>(&self) -> Memo<R>
    where
        R: Layered + PartialEq + 'static,
        Document<R>: LiveEdit + Clone + Default,
    {
        let editor = *self;
        let resolved = editor.resolved_settings::<R>(editor.block_id());
        create_memo(move || resolved.with(Resolution::value))
    }

    fn inherited_settings<R>(&self) -> Memo<R>
    where
        R: Layered + PartialEq + 'static,
        Document<R>: LiveEdit + Clone + Default,
    {
        let editor = *self;
        create_memo(move || {
            let below = RootSettings::default()
                .read(&*state(editor))
                .map(|held| {
                    layers(
                        &*state(editor),
                        &held.settings,
                        R::CONTENT_TYPE,
                        held.settings.profile(editor.client_id()),
                    )
                    .below(editor.block_id())
                })
                .unwrap_or_default();
            be_block_content::layered(below.into_iter().filter_map(|block| {
                editor
                    .content_signal::<Document<R>>(block)
                    .read(|content| content.root())
                    .ok()
            }))
        })
    }

    fn ensure_settings_block(&self, owner: Uuid) -> Option<Uuid> {
        if let Some(found) = untrack(|| self.settings_block(owner)) {
            return Some(found);
        }
        create_settings_block(*self, owner, SettingsContent::default())
    }

    fn ensure_block_kind<R>(&self, owner: Uuid, content: Document<R>) -> Option<Uuid>
    where
        R: Layered + 'static,
        Document<R>: BlockContent,
    {
        let kind = R::CONTENT_TYPE;
        if EDIT_KINDS.contains(&kind) {
            return ensure_edit_kind::<R>(*self, owner, content);
        }
        let existing = untrack(|| self.settings_block(owner));
        let block = Uuid::now_v7();
        let settings = match existing {
            Some(settings) => {
                if let Some(found) = state(*self)
                    .settings
                    .borrow()
                    .created_kinds
                    .get(&(settings, kind))
                {
                    return Some(*found);
                }
                let held = self.content_signal::<SettingsContent>(settings);
                let own = untrack(|| held.read(|content| content.root().kind(kind))).ok()?;
                if let Some(found) = own {
                    return Some(found);
                }
                held.operate(Settings::set_kind(kind, block));
                settings
            }
            None => {
                let mut content = SettingsContent::default();
                content.apply(&Settings::set_kind(kind, block));
                create_settings_block(*self, owner, content)?
            }
        };
        self.create_block(NewBlock {
            id: block,
            owner_only: R::VISIBILITY.owner_only(),
            ..NewBlock::of(&content, BlockParent::Block(settings))
        });
        if R::VISIBILITY == KindVisibility::Inside {
            // Made for the person, not asked by them: a refusal leaves it members-only, which
            // its row shows.
            self.then(
                self.set_access(block, ANYONE_INSIDE, AccessLevel::View),
                |_| {},
            );
        }
        state(*self)
            .settings
            .borrow_mut()
            .created_kinds
            .insert((settings, kind), block);
        Some(block)
    }

    fn change_block_kind<R>(&self, owner: Uuid, edit: be_block_content::Edit) -> Option<Uuid>
    where
        R: Layered + 'static,
        Document<R>: BlockContent + LiveEdit<Op = be_block_content::Edit> + Clone + Default,
    {
        let kinds = self.kinds_above(owner);
        let here = untrack(|| {
            kinds.with(|kinds| {
                kinds
                    .get(&R::CONTENT_TYPE)
                    .filter(|set| set.owner == owner)
                    .map(|set| set.block)
            })
        })
        .or_else(|| {
            let settings = untrack(|| self.settings_block(owner))?;
            state(*self)
                .settings
                .borrow()
                .created_kinds
                .get(&(settings, R::CONTENT_TYPE))
                .copied()
        });
        if let Some(block) = here {
            self.content_signal::<Document<R>>(block).operate(edit);
            return Some(block);
        }
        let mut content = Document::<R>::default();
        content.apply(&edit);
        self.ensure_block_kind::<R>(owner, content)
    }

    fn clear_block_kind(&self, settings: Uuid, kind: Uuid) {
        let editor = *self;
        if EDIT_KINDS.contains(&kind) {
            let owner = untrack(|| editor.settings_owner(settings)).unwrap_or(settings);
            let Some(block) = untrack(|| editor.edit_kind(owner, kind)) else {
                return;
            };
            state(editor)
                .settings
                .borrow_mut()
                .created_kinds
                .remove(&(owner, kind));
            editor.define(owner, edit_kind_key(kind).definition(None));
            editor.delete_block(block, kind, BlockParent::Block(owner));
            return;
        }
        let held = editor.content_signal::<SettingsContent>(settings);
        let Ok(Some(block)) = untrack(|| held.read(|content| content.root().kind(kind))) else {
            return;
        };
        state(editor)
            .settings
            .borrow_mut()
            .created_kinds
            .remove(&(settings, kind));
        editor.delete_block(block, kind, BlockParent::Block(settings));
    }

    fn available_tags(&self, block: Uuid) -> Memo<Vec<Uuid>> {
        let editor = *self;
        let resolved = editor.resolved_settings::<Tags>(block);
        create_memo(move || resolved.with(|resolved| resolved.value().tags()))
    }

    fn set_tagged(&self, block: Uuid, tag: Uuid, on: bool) {
        let Some(info) = self.info(block).current() else {
            return;
        };
        let tags = retagged(&info.metadata, tag, on);
        let value = (!tags.is_empty()).then_some(tags);
        self.define(block, TAGGED.definition(value.as_ref()));
    }

    fn workspace_tags(&self, block: Uuid) -> Option<Uuid> {
        let owner = untrack(|| self.workspace_of(block))?;
        self.ensure_block_kind::<Tags>(owner, TagsContent::default())
    }

    fn personal_tags(&self) -> Option<Uuid> {
        let client = self.client_id();
        RootSetting::<TagsContent>::default().ensure(&*state(*self), client)
    }

    fn add_tag(&self, tags: Uuid, name: &str, color: TagColor) -> Uuid {
        let tag = Tag {
            name: name.trim().to_owned(),
            color,
        };
        let content = TagContent::new(&tag);
        let created = self.create(&content, BlockParent::Block(tags));
        self.content_signal::<TagsContent>(tags)
            .operate(Tags::add(created));
        created
    }

    fn remove_tag(&self, tags: Uuid, tag: Uuid) {
        let editor = *self;
        editor
            .content_signal::<TagsContent>(tags)
            .operate(Tags::remove(tag));
        editor.delete_block(tag, TagContent::CONTENT_TYPE, BlockParent::Block(tags));
    }
}

fn walk(editor: Editor, block: Uuid) -> KindsAbove {
    let mut found = KindsAbove::new();
    let mut current = block;
    for _ in 0..MAX_DEPTH {
        let Some(info) = editor
            .info(current)
            .get()
            .filter(|info| info.access.can_view())
        else {
            open_above(editor, block, &mut found);
            break;
        };
        for kind in EDIT_KINDS {
            if let Some(set) = editor.edit_kind(current, kind)
                && held_by(editor, set, kind, current)
            {
                found.entry(kind).or_insert(SetKind {
                    owner: current,
                    settings: current,
                    block: set,
                });
            }
        }
        if let Some(settings) = editor.settings_block(current)
            && held_by(editor, settings, Settings::CONTENT_TYPE, current)
        {
            let kinds = editor
                .content_signal::<SettingsContent>(settings)
                .read(|content| content.root().kinds.clone())
                .unwrap_or_default();
            for (kind, BlockRef(set)) in kinds.iter() {
                if !held_by(editor, *set, *kind, settings) {
                    continue;
                }
                found.entry(*kind).or_insert(SetKind {
                    owner: current,
                    settings,
                    block: *set,
                });
            }
        }
        let Some(BlockParent::Block(parent)) = info.parent else {
            break;
        };
        current = parent;
    }
    found
}

fn held_by(editor: Editor, block: Uuid, block_type: Uuid, parent: Uuid) -> bool {
    if editor.info(block).get().is_none() {
        let state = state(editor);
        let mut cache = state.settings.borrow_mut();
        cache
            .held
            .entry(block)
            .or_insert_with(|| state.shared.run(|| editor.blocks(BlockQuery::Block(block))));
    }
    editor.info(block).get().is_some_and(|info| {
        info.block_type == block_type && info.parent == Some(BlockParent::Block(parent))
    })
}

fn open_above(editor: Editor, block: Uuid, found: &mut KindsAbove) {
    let open = state(editor)
        .settings
        .borrow()
        .walks
        .get(&block)
        .map(|[_, _, open]| open.get().unwrap_or_default())
        .unwrap_or_default();
    for info in open {
        let Some(BlockParent::Block(settings)) = info.parent else {
            continue;
        };
        found.entry(info.block_type).or_insert(SetKind {
            owner: settings,
            settings,
            block: info.id,
        });
    }
}

/// Reads every block the account's settings of the kind `R` come from on this device from now
/// on, as the editor opened knowing them (`Toolkit::settings_blocks`), so they all arrive
/// together: following them, each names the next only once it was read.
pub(crate) fn hold_settings<R>(editor: Editor)
where
    R: Layered + PartialEq + 'static,
    Document<R>: LiveEdit + Clone + Default,
{
    for (block, block_type) in Toolkit::of(editor).settings_blocks().iter() {
        if *block_type == Settings::CONTENT_TYPE {
            editor.content_signal::<SettingsContent>(*block);
        } else if *block_type == SettingsProfile::CONTENT_TYPE {
            editor.content_signal::<SettingsProfileContent>(*block);
        } else if *block_type == R::CONTENT_TYPE {
            editor.content_signal::<Document<R>>(*block);
        }
    }
}

fn create_settings_block(editor: Editor, owner: Uuid, content: SettingsContent) -> Option<Uuid> {
    if !editor.access(owner).current().can_manage() {
        return None;
    }
    let settings = editor.create(&content, BlockParent::Block(owner));
    editor.define(owner, SETTINGS.definition(Some(&BlockRef(settings))));
    state(editor)
        .settings
        .borrow_mut()
        .created
        .insert(owner, settings);
    Some(settings)
}

fn ensure_edit_kind<R>(editor: Editor, owner: Uuid, content: Document<R>) -> Option<Uuid>
where
    R: Layered + 'static,
    Document<R>: BlockContent,
{
    let kind = R::CONTENT_TYPE;
    if let Some(found) = untrack(|| editor.edit_kind(owner, kind)) {
        return Some(found);
    }
    if !editor.access(owner).current().can_edit() {
        return None;
    }
    let block = Uuid::now_v7();
    editor.create_block(NewBlock {
        id: block,
        ..NewBlock::of(&content, BlockParent::Block(owner))
    });
    editor.define(
        owner,
        edit_kind_key(kind).definition(Some(&BlockRef(block))),
    );
    if R::VISIBILITY == KindVisibility::Inside {
        // Made for the person, not asked by them: a refusal leaves it members-only, which
        // its row shows.
        editor.then(
            editor.set_access(block, ANYONE_INSIDE, AccessLevel::View),
            |_| {},
        );
    }
    state(editor)
        .settings
        .borrow_mut()
        .created_kinds
        .insert((owner, kind), block);
    Some(block)
}
