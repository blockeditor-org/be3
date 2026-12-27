//! The apps the block stack takes of those its host staged (be-host-staged), and the
//! block types they and the stack provide: an app whose manifest declares a block type another
//! provides first, reuses an editor's or a host component's id, or edits a type nobody
//! provides, is left out, and says why.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use be_block::{
    DisplaySettingsContent, HomeContent, OfflineSettingsContent, OrganizationPoliciesContent,
    PrefixRegistryContent, SettingsContent, SettingsProfileContent, TagContent, TagsContent,
};
use be_block_content::BlockContent;
use be_block_input::{InputRemapperContent, InputSettingsContent};
use be_block_repository::{CheckoutContent, RepositoryContent};
use be_sdk_api::{BlockTypeDescriptor, ChildOperations, Press};
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

/// The apps the stack takes, and every block type provided.
pub struct Apps {
    manifests: Vec<Arc<AppManifest>>,
    types: HashMap<Uuid, BlockTypeDescriptor>,
    errors: Vec<String>,
}

impl Default for Apps {
    fn default() -> Self {
        Self {
            manifests: Vec::new(),
            types: block_types(&[]),
            errors: Vec::new(),
        }
    }
}

/// The block types the stack provides with those `manifests` declare, by content type.
pub fn block_types(manifests: &[Arc<AppManifest>]) -> HashMap<Uuid, BlockTypeDescriptor> {
    host_block_types()
        .into_iter()
        .chain(
            manifests
                .iter()
                .flat_map(|manifest| &manifest.block_types)
                .map(|block_type| block_type.descriptor.clone()),
        )
        .map(|descriptor| (Uuid::from_bytes(descriptor.block_type), descriptor))
        .collect()
}

impl Apps {
    /// Those of `staged` the stack takes, in their order.
    pub fn of(staged: &be_host_staged::Apps) -> Self {
        let mut apps = Self::default();
        apps.errors.extend(staged.errors().iter().cloned());
        for manifest in staged.manifests() {
            apps.add(manifest);
        }
        apps.settle();
        apps
    }

    pub fn manifests(&self) -> &[Arc<AppManifest>] {
        &self.manifests
    }

    /// Why an app staged was left out, its staging's reasons first.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    fn add(&mut self, manifest: &Arc<AppManifest>) {
        let source = &manifest.identity.id;
        if let Some(block_type) = manifest
            .block_types
            .iter()
            .map(|block_type| Uuid::from_bytes(block_type.content_type()))
            .find(|block_type| self.types.contains_key(block_type))
        {
            self.errors.push(format!(
                "{source}: {block_type} is a block type the host or an app found first already provides"
            ));
            return;
        }
        if let Some(editor) = manifest.editors.iter().find(|editor| {
            self.manifests
                .iter()
                .flat_map(|existing| &existing.editors)
                .any(|existing| existing.id == editor.id)
        }) {
            self.errors.push(format!(
                "{source}: {} is already the id of an editor that was found first",
                Uuid::from_bytes(editor.id)
            ));
            return;
        }
        // One host per type across every app, so what a type's share dialog offers never
        // depends on which app was found first.
        if let Some(host) = manifest.hosts.iter().find(|host| {
            self.manifests
                .iter()
                .flat_map(|existing| &existing.hosts)
                .any(|existing| existing.edits == host.edits)
        }) {
            self.errors.push(format!(
                "{source}: {} already has a host component in an app found first",
                Uuid::from_bytes(host.edits)
            ));
            return;
        }
        for block_type in &manifest.block_types {
            self.types.insert(
                Uuid::from_bytes(block_type.content_type()),
                block_type.descriptor.clone(),
            );
        }
        self.manifests.push(Arc::clone(manifest));
    }

    fn settle(&mut self) {
        loop {
            let Some(index) = self.manifests.iter().position(|manifest| {
                Self::unprovided(manifest).any(|block_type| !self.types.contains_key(&block_type))
            }) else {
                return;
            };
            let manifest = self.manifests.remove(index);
            let missing = Self::unprovided(&manifest)
                .find(|block_type| !self.types.contains_key(block_type))
                .unwrap_or_default();
            self.errors.push(format!(
                "{}: {missing} is not a block type the host or any app provides",
                manifest.identity.id
            ));
            self.types = block_types(&self.manifests);
        }
    }

    fn unprovided(manifest: &AppManifest) -> impl Iterator<Item = Uuid> + '_ {
        manifest
            .editors
            .iter()
            .flat_map(|editor| {
                editor
                    .edits
                    .block_type()
                    .into_iter()
                    .chain(editor.templates.iter().map(|template| template.block_type))
            })
            .map(Uuid::from_bytes)
    }
}

/// The staged apps the stack's apps were last made of, and those.
static APPS: Mutex<Option<(Arc<be_host_staged::Apps>, Arc<Apps>)>> = Mutex::new(None);

/// The apps the stack takes of those staged now, made again only once those are others.
pub fn apps() -> Arc<Apps> {
    let staged = be_host_staged::apps();
    let mut held = APPS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((of, apps)) = &*held
        && Arc::ptr_eq(of, &staged)
    {
        return Arc::clone(apps);
    }
    let apps = Arc::new(Apps::of(&staged));
    *held = Some((staged, Arc::clone(&apps)));
    apps
}

pub fn manifests() -> Vec<Arc<AppManifest>> {
    apps().manifests.clone()
}

pub fn block_type(content_type: Uuid) -> Option<BlockTypeDescriptor> {
    apps().types.get(&content_type).cloned()
}

pub fn exported_whole(content_type: Uuid) -> bool {
    apps()
        .manifests
        .iter()
        .flat_map(|manifest| &manifest.block_types)
        .any(|block_type| {
            block_type.exported_whole && Uuid::from_bytes(block_type.content_type()) == content_type
        })
}

/// Whether an app's manifest says `content_type` counts what is unread (`counts_unread`), so the
/// stack starts its module to count it (`unread`).
pub fn counts_unread(content_type: Uuid) -> bool {
    apps()
        .manifests
        .iter()
        .flat_map(|manifest| &manifest.block_types)
        .any(|block_type| {
            block_type.counts_unread && Uuid::from_bytes(block_type.content_type()) == content_type
        })
}

/// The levels a block of `content_type` is shared at when it is hosted: an app's manifest names
/// a host component that runs on it (projects/be3/guides/apps/host_services.md, "Host components"), with the
/// levels it offers (projects/be3/guides/blocks/hosted.md, "The share dialog"). Empty for a type no host
/// component runs on.
pub fn offered_levels(content_type: Uuid) -> Vec<be_sdk_manifest::OfferedLevel> {
    apps()
        .manifests
        .iter()
        .flat_map(|manifest| &manifest.hosts)
        .find(|host| host.edits == content_type.into_bytes())
        .map(|host| host.levels.clone())
        .unwrap_or_default()
}

/// Whether the app `app` remaps input: it has an editor for the remapper block, which names the
/// module among its data files that does.
pub fn remaps_input(app: &str) -> bool {
    let remapper = InputRemapperContent::CONTENT_TYPE.into_bytes();
    apps().manifests.iter().any(|manifest| {
        manifest.identity.id == app
            && manifest
                .editors
                .iter()
                .any(|editor| editor.edits.block_type() == Some(remapper))
    })
}

fn described(content_type: Uuid, name: &str, icon: &str, color: [u8; 3]) -> BlockTypeDescriptor {
    BlockTypeDescriptor {
        block_type: content_type.into_bytes(),
        display_name: name.to_owned(),
        color: Some(color),
        icon_codepoint: icon.to_owned(),
        children: ChildOperations::default(),
        press: Press::Open,
        plain_file: false,
        frozen: false,
    }
}

pub fn host_block_types() -> Vec<BlockTypeDescriptor> {
    const BLUE: [u8; 3] = [65, 145, 210];
    const GREEN: [u8; 3] = [44, 158, 128];
    const PURPLE: [u8; 3] = [155, 112, 211];
    const TEAL: [u8; 3] = [64, 155, 173];
    const GOLD: [u8; 3] = [172, 145, 47];
    vec![
        described(CheckoutContent::CONTENT_TYPE, "Checkout", "\u{e125}", BLUE),
        described(
            DisplaySettingsContent::CONTENT_TYPE,
            "Display",
            "\u{e603}",
            BLUE,
        ),
        described(
            InputRemapperContent::CONTENT_TYPE,
            "Input Remaps",
            "\u{e284}",
            PURPLE,
        ),
        described(
            InputSettingsContent::CONTENT_TYPE,
            "Input",
            "\u{e284}",
            GREEN,
        ),
        described(
            OfflineSettingsContent::CONTENT_TYPE,
            "Offline",
            "\u{e154}",
            TEAL,
        ),
        described(
            OrganizationPoliciesContent::CONTENT_TYPE,
            "Organization policies",
            "\u{e154}",
            TEAL,
        ),
        described(
            RepositoryContent::CONTENT_TYPE,
            "Repository",
            "\u{e40a}",
            GOLD,
        ),
        described(SettingsContent::CONTENT_TYPE, "Settings", "\u{e154}", TEAL),
        described(
            PrefixRegistryContent::CONTENT_TYPE,
            "Database prefixes",
            "\u{e154}",
            TEAL,
        ),
        described(TagsContent::CONTENT_TYPE, "Tags", "\u{e154}", TEAL),
        described(TagContent::CONTENT_TYPE, "Tag", "\u{e154}", TEAL),
        described(HomeContent::CONTENT_TYPE, "Home", "\u{e154}", TEAL),
        described(
            SettingsProfileContent::CONTENT_TYPE,
            "Settings Profile",
            "\u{e154}",
            GOLD,
        ),
    ]
}
