use std::time::Duration;

use be_block_commit::DAY;
use be_block_model::{Document, Edit, Map, Misread, Model, ObjectId};
use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::resolution::{Resolution, SettingsSource};
use be_block_content::Root;
use be_block_content::layered::{KindRule, Layered, union};

const SETTINGS_MASK: u128 = 0x6f72_6761_6e69_7a61_7469_6f6e_2d73_6574;

pub fn organization_settings(organization: Uuid) -> Uuid {
    Uuid::from_u128(organization.as_u128() ^ SETTINGS_MASK)
}

const MY_FILES_MASK: u128 = 0x6d79_2d66_696c_6573_2d6f_662d_6163_6374;

pub const fn my_files(organization: Uuid, account: Uuid) -> Uuid {
    Uuid::from_u128(organization.as_u128() ^ account.as_u128() ^ MY_FILES_MASK)
}

pub fn my_files_of(organization: Uuid, block: Uuid) -> Uuid {
    Uuid::from_u128(organization.as_u128() ^ block.as_u128() ^ MY_FILES_MASK)
}

const UNFILED_MASK: u128 = 0x756e_6669_6c65_642d_6f66_2d61_6363_7473;

pub use be_block_graph::UNFILED_TYPE;

/// The account's Unfiled in an organization: where blocks made without a place the person
/// chose go, so My files holds only what they put there.
pub const fn unfiled(organization: Uuid, account: Uuid) -> Uuid {
    Uuid::from_u128(organization.as_u128() ^ account.as_u128() ^ UNFILED_MASK)
}

/// The account whose Unfiled `block` would be.
pub fn unfiled_of(organization: Uuid, block: Uuid) -> Uuid {
    Uuid::from_u128(organization.as_u128() ^ block.as_u128() ^ UNFILED_MASK)
}

pub const SYSTEM_TYPES: [Uuid; 2] = [
    crate::settings::Settings::CONTENT_TYPE,
    crate::settings::SettingsProfile::CONTENT_TYPE,
];

pub fn is_workspace_type(content_type: Uuid) -> bool {
    !SYSTEM_TYPES.contains(&content_type)
        && content_type != UNFILED_TYPE
        && content_type != <crate::AccountBlock as be_block_content::Root>::CONTENT_TYPE
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Allowance {
    #[default]
    #[schema(default)]
    Allowed,
    Blocked,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum WhoMay {
    #[default]
    #[schema(default)]
    Everyone,
    Administrators,
}

/// Who a share link on the organization's blocks may admit (projects/be3/guides/blocks/keys.md, "Share
/// links"): the most its maker may choose.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum LinkSharing {
    /// Its members alone.
    #[default]
    #[schema(default)]
    Members,
    /// Any account on the server, which joins as a guest; only while the organization shares
    /// outside it.
    Anyone,
    /// No one: no share link is made or opened.
    Off,
}

/// What a policy that is unset in a layer is while something in the layer does not read (`misread`):
/// the strictest there is, as it may be the one that does not read, set by a newer build to what
/// this one would otherwise allow. One by which something is deleted is never this: nothing is
/// deleted on a policy that could not be read.
fn unread<P>(misread: Option<Misread>, strictest: P) -> Option<P> {
    misread.map(|_| strictest)
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct OrganizationPolicies {
    pub outside_sharing: Option<Allowance>,
    pub workspace_creation: Option<WhoMay>,
    pub history_days: Option<u32>,
    /// Bytes of encrypted objects the server keeps for the organization.
    pub storage_quota: Option<u64>,
    /// Who share links may admit.
    pub link_sharing: Option<LinkSharing>,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

impl OrganizationPolicies {
    pub fn shares_outside(&self) -> bool {
        let outside = self.outside_sharing;
        outside
            .or(unread(self.misread, Allowance::Blocked))
            .unwrap_or_default()
            == Allowance::Allowed
    }

    /// Who share links may admit as the policies stand: no one from outside where nothing is
    /// shared outside.
    pub fn link_sharing(&self) -> LinkSharing {
        let links = self.link_sharing;
        match links
            .or(unread(self.misread, LinkSharing::Off))
            .unwrap_or_default()
        {
            LinkSharing::Anyone if !self.shares_outside() => LinkSharing::Members,
            other => other,
        }
    }

    pub fn set_link_sharing(value: Option<LinkSharing>) -> Edit {
        Self::LINK_SHARING.set(ObjectId::ROOT, &value).into()
    }

    pub fn workspace_creation(&self) -> WhoMay {
        self.workspace_creation
            .or(unread(self.misread, WhoMay::Administrators))
            .unwrap_or_default()
    }

    /// Forever while the days may be what does not read.
    pub fn history_kept_for(&self) -> i64 {
        match (self.history_days, self.misread) {
            (None, Some(_)) => i64::MAX,
            (days, _) => i64::from(days.unwrap_or(0)) * DAY,
        }
    }

    pub fn quota(&self) -> Option<u64> {
        self.storage_quota.filter(|quota| *quota > 0)
    }

    pub fn set_outside_sharing(value: Option<Allowance>) -> Edit {
        Self::OUTSIDE_SHARING.set(ObjectId::ROOT, &value).into()
    }

    pub fn set_workspace_creation(value: Option<WhoMay>) -> Edit {
        Self::WORKSPACE_CREATION.set(ObjectId::ROOT, &value).into()
    }

    pub fn set_history_days(value: Option<u32>) -> Edit {
        Self::HISTORY_DAYS.set(ObjectId::ROOT, &value).into()
    }

    pub fn set_storage_quota(value: Option<u64>) -> Edit {
        Self::STORAGE_QUOTA.set(ObjectId::ROOT, &value).into()
    }
}

impl Root for OrganizationPolicies {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6f72_6761_6e69_7a61_7469_6f6e_2d70_6f6c);
}

impl Layered for OrganizationPolicies {
    const NAME: &'static str = "Organization";
    const RULE: KindRule = KindRule::Policy;

    fn over(&self, lower: &Self) -> Self {
        Self {
            outside_sharing: self.outside_sharing.or(lower.outside_sharing),
            workspace_creation: self.workspace_creation.or(lower.workspace_creation),
            history_days: self.history_days.or(lower.history_days),
            storage_quota: self.storage_quota.or(lower.storage_quota),
            link_sharing: self.link_sharing.or(lower.link_sharing),
            misread: self.misread.or(lower.misread),
        }
    }
}

pub type OrganizationPoliciesContent = Document<OrganizationPolicies>;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum OfflinePolicy {
    Required,
    #[default]
    #[schema(default)]
    Allowed,
    Blocked,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum LostAccess {
    #[default]
    #[schema(default)]
    Keep,
    Delete,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct OfflineSettings {
    pub policy: Option<OfflinePolicy>,
    pub workspaces: Map<Uuid, bool>,
    pub on_lost_access: Option<LostAccess>,
    pub grace_days: Option<u32>,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct OfflineChoice {
    pub keep: bool,
    pub fixed: bool,
    pub on_lost_access: LostAccess,
    pub grace: Duration,
}

impl OfflineSettings {
    pub const DEFAULT_GRACE_DAYS: u32 = 7;

    pub fn set_policy(policy: Option<OfflinePolicy>) -> Edit {
        Self::POLICY.set(ObjectId::ROOT, &policy).into()
    }

    pub fn keep_workspace(workspace: Uuid, keep: Option<bool>) -> Edit {
        Self::WORKSPACES
            .put(ObjectId::ROOT, &workspace, keep.as_ref())
            .into()
    }

    pub fn set_on_lost_access(value: Option<LostAccess>) -> Edit {
        Self::ON_LOST_ACCESS.set(ObjectId::ROOT, &value).into()
    }

    pub fn set_grace_days(days: Option<u32>) -> Edit {
        Self::GRACE_DAYS.set(ObjectId::ROOT, &days).into()
    }

    /// Why this build does not read all the organization set, if it does not.
    pub fn unread_policy(resolution: &Resolution<Self>) -> Option<Misread> {
        organization(resolution, |layer| layer.misread)
    }

    pub fn choice(resolution: &Resolution<Self>, workspace: Uuid, personal: bool) -> OfflineChoice {
        let policy = organization(resolution, |layer| {
            layer
                .policy
                .or(unread(layer.misread, OfflinePolicy::Blocked))
        });
        let own = resolution.value().workspaces.get(&workspace).copied();
        let (keep, fixed) = match policy.unwrap_or_default() {
            OfflinePolicy::Required => (true, true),
            OfflinePolicy::Blocked => (false, true),
            OfflinePolicy::Allowed => (own.unwrap_or(true), false),
        };
        // While something does not read, it may be the days the edits were to be kept.
        let on_lost_access = match personal || Self::unread_policy(resolution).is_some() {
            true => LostAccess::Keep,
            false => organization(resolution, |layer| layer.on_lost_access).unwrap_or_default(),
        };
        let days =
            organization(resolution, |layer| layer.grace_days).unwrap_or(Self::DEFAULT_GRACE_DAYS);
        OfflineChoice {
            keep,
            fixed,
            on_lost_access,
            grace: Duration::from_secs(u64::from(days) * 24 * 60 * 60),
        }
    }
}

fn organization<V>(
    resolution: &Resolution<OfflineSettings>,
    get: impl Fn(&OfflineSettings) -> Option<V>,
) -> Option<V> {
    [
        SettingsSource::OrganizationPolicy,
        SettingsSource::OrganizationDefault,
    ]
    .into_iter()
    .find_map(|source| resolution.layer(source).and_then(&get))
}

impl Root for OfflineSettings {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6f66_666c_696e_652d_7365_7474_696e_6773);
}

impl Layered for OfflineSettings {
    const NAME: &'static str = "Offline";

    fn over(&self, lower: &Self) -> Self {
        Self {
            policy: self.policy.or(lower.policy),
            workspaces: union(&self.workspaces, &lower.workspaces),
            on_lost_access: self.on_lost_access.or(lower.on_lost_access),
            grace_days: self.grace_days.or(lower.grace_days),
            misread: self.misread.or(lower.misread),
        }
    }
}

pub type OfflineSettingsContent = Document<OfflineSettings>;
