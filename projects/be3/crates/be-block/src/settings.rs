use be_block_model::{Change, Document, Edit, Map, Model, ObjectId};
use uuid::Uuid;

use crate::device_class::DeviceClass;
use be_block_content::layered::union;
use be_block_content::{ChildChange, Root};

pub use crate::resolution::{Resolution, ResolutionLayers, SettingsSource};

/// Whether an owner-only kind may be made under a block of `parent_type` that the maker
/// authored: its `Settings` block or one of its `SettingsProfile`s, the only places a kind
/// readable by its owner alone belongs.
pub fn holds_owner_only(parent_type: Uuid) -> bool {
    parent_type == <Settings as Root>::CONTENT_TYPE
        || parent_type == <SettingsProfile as Root>::CONTENT_TYPE
}

/// A person's settings on all their devices. No field of it may be `critical` or hold a `closed`
/// enum: a device whose build doesn't know one could write nothing here (`Object::is_locked`), and
/// would make itself a new profile and session at each start.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Settings {
    pub kinds: Map<Uuid, Uuid>,
    pub profiles: Map<Uuid, ()>,
    pub sessions: Map<Uuid, ()>,
    pub device_profiles: Map<Uuid, Uuid>,
    pub device_sessions: Map<(Uuid, Uuid), Uuid>,
    pub policies: Map<Uuid, Uuid>,
}

impl Settings {
    pub fn merged(held: impl IntoIterator<Item = Self>) -> Self {
        held.into_iter()
            .reduce(|upper, lower| Self {
                kinds: union(&upper.kinds, &lower.kinds),
                profiles: union(&upper.profiles, &lower.profiles),
                sessions: union(&upper.sessions, &lower.sessions),
                device_profiles: union(&upper.device_profiles, &lower.device_profiles),
                device_sessions: union(&upper.device_sessions, &lower.device_sessions),
                policies: union(&upper.policies, &lower.policies),
            })
            .unwrap_or_default()
    }

    pub fn kind(&self, kind: Uuid) -> Option<Uuid> {
        self.kinds.get(&kind).copied()
    }

    pub fn set_kind(kind: Uuid, block: Uuid) -> Edit {
        Self::KINDS.put(ObjectId::ROOT, &kind, Some(&block)).into()
    }

    pub fn policy(&self, kind: Uuid) -> Option<Uuid> {
        self.policies.get(&kind).copied()
    }

    pub fn set_policy(kind: Uuid, block: Uuid) -> Edit {
        Self::POLICIES
            .put(ObjectId::ROOT, &kind, Some(&block))
            .into()
    }

    pub fn layers(
        &self,
        kind: Uuid,
        profile: Option<&SettingsProfile>,
    ) -> be_block_content::Layers {
        be_block_content::Layers {
            every_device: self.kind(kind),
            this_device: profile.and_then(|profile| profile.kind(kind)),
        }
    }

    pub fn profile(&self, client: Uuid) -> Option<Uuid> {
        self.device_profiles
            .get(&client)
            .copied()
            .filter(|profile| self.profiles.contains_key(profile))
    }

    pub fn profiles(&self) -> Vec<Uuid> {
        self.profiles.keys().copied().collect()
    }

    pub fn add_profile(client: Uuid, profile: Uuid) -> Edit {
        [
            Self::PROFILES.put(ObjectId::ROOT, &profile, Some(&())),
            Self::DEVICE_PROFILES.put(ObjectId::ROOT, &client, Some(&profile)),
        ]
        .into_iter()
        .collect()
    }

    pub fn list_profile(profile: Uuid) -> Edit {
        Self::PROFILES
            .put(ObjectId::ROOT, &profile, Some(&()))
            .into()
    }

    pub fn use_profile(client: Uuid, profile: Uuid) -> Edit {
        Self::DEVICE_PROFILES
            .put(ObjectId::ROOT, &client, Some(&profile))
            .into()
    }

    pub fn session(&self, shell: Uuid, client: Uuid) -> Option<Uuid> {
        self.device_sessions
            .get(&(client, shell))
            .copied()
            .filter(|session| self.sessions.contains_key(session))
    }

    pub fn sessions(&self) -> Vec<Uuid> {
        self.sessions.keys().copied().collect()
    }

    pub fn add_session(shell: Uuid, client: Uuid, session: Uuid) -> Edit {
        [
            Self::SESSIONS.put(ObjectId::ROOT, &session, Some(&())),
            Self::DEVICE_SESSIONS.put(ObjectId::ROOT, &(client, shell), Some(&session)),
        ]
        .into_iter()
        .collect()
    }

    pub fn list_session(session: Uuid) -> Edit {
        Self::SESSIONS
            .put(ObjectId::ROOT, &session, Some(&()))
            .into()
    }

    pub fn use_session(shell: Uuid, client: Uuid, session: Uuid) -> Edit {
        Self::DEVICE_SESSIONS
            .put(ObjectId::ROOT, &(client, shell), Some(&session))
            .into()
    }

    fn repoint(&self, old: Uuid, new: Option<Uuid>) -> Edit {
        let mut changes: Vec<Change> = Vec::new();
        changes.extend(
            self.kinds
                .iter()
                .filter(|(_, block)| **block == old)
                .map(|(kind, _)| Self::KINDS.put(ObjectId::ROOT, kind, new.as_ref())),
        );
        changes.extend(
            self.policies
                .iter()
                .filter(|(_, block)| **block == old)
                .map(|(kind, _)| Self::POLICIES.put(ObjectId::ROOT, kind, new.as_ref())),
        );
        changes.extend(
            self.device_profiles
                .iter()
                .filter(|(_, profile)| **profile == old)
                .map(|(client, _)| Self::DEVICE_PROFILES.put(ObjectId::ROOT, client, new.as_ref())),
        );
        changes.extend(
            self.device_sessions
                .iter()
                .filter(|(_, session)| **session == old)
                .map(|(key, _)| Self::DEVICE_SESSIONS.put(ObjectId::ROOT, key, new.as_ref())),
        );
        for (listed, field) in [
            (&self.profiles, Self::PROFILES),
            (&self.sessions, Self::SESSIONS),
        ] {
            if listed.contains_key(&old) {
                changes.push(field.put(ObjectId::ROOT, &old, None));
                changes.extend(new.map(|new| field.put(ObjectId::ROOT, &new, Some(&()))));
            }
        }
        changes.into_iter().collect()
    }
}

impl Root for Settings {
    const CONTENT_TYPE: Uuid = be_block_graph::SETTINGS_TYPE;

    fn references(document: &Document<Self>, _: Option<Uuid>) -> Vec<Uuid> {
        let held = document.root();
        let mut references: Vec<Uuid> = held
            .kinds
            .values()
            .chain(held.policies.values())
            .chain(held.profiles.keys())
            .chain(held.sessions.keys())
            .copied()
            .collect();
        references.sort_unstable();
        references.dedup();
        references
    }

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let held = document.root();
        match change {
            ChildChange::Add(_) | ChildChange::Reorder { .. } => None,
            ChildChange::Delete(old) => Some(held.repoint(old, None)),
            ChildChange::Replace { old, new } => Some(held.repoint(old, Some(new))),
        }
    }
}

pub type SettingsContent = Document<Settings>;

/// The settings of a device, or of several alike. Nothing in it is `critical` or `closed` either,
/// so that an older build still sets the kinds it knows.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct SettingsProfile {
    pub kinds: Map<Uuid, Uuid>,
    pub class: Option<DeviceClass>,
}

impl SettingsProfile {
    pub fn set_class(class: Option<DeviceClass>) -> Edit {
        Self::CLASS.set(ObjectId::ROOT, &class).into()
    }

    pub fn kind(&self, kind: Uuid) -> Option<Uuid> {
        self.kinds.get(&kind).copied()
    }

    pub fn set_kind(kind: Uuid, block: Uuid) -> Edit {
        Self::KINDS.put(ObjectId::ROOT, &kind, Some(&block)).into()
    }
}

impl Root for SettingsProfile {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x7365_7474_696e_6773_2d70_726f_6669_6c65);

    fn references(document: &Document<Self>, _: Option<Uuid>) -> Vec<Uuid> {
        let held = document.root();
        let mut references: Vec<Uuid> = held.kinds.values().copied().collect();
        references.sort_unstable();
        references.dedup();
        references
    }

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let held = document.root();
        let (old, new) = match change {
            ChildChange::Add(_) | ChildChange::Reorder { .. } => return None,
            ChildChange::Delete(old) => (old, None),
            ChildChange::Replace { old, new } => (old, Some(new)),
        };
        Some(
            held.kinds
                .iter()
                .filter(|(_, block)| **block == old)
                .map(|(kind, _)| Self::KINDS.put(ObjectId::ROOT, kind, new.as_ref()))
                .collect(),
        )
    }
}

pub type SettingsProfileContent = Document<SettingsProfile>;
