use super::*;
use crate::{
    LinkSharing, LostAccess, OfflineSettings, OfflineSettingsContent, OrganizationPolicies,
    OrganizationPoliciesContent, Resolution, ResolutionLayers, WhoMay,
};
use be_block_model::{Document, Model};
use be_wasm_schema::Schema;

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerWhoMay {
    #[default]
    #[schema(default)]
    Everyone,
    Administrators,
    Owners,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerPolicies {
    workspace_creation: Option<NewerWhoMay>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerOffline {
    Required,
    #[default]
    #[schema(default)]
    Allowed,
    Blocked,
    OnPremises,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerOfflineSettings {
    policy: Option<NewerOffline>,
}

/// The strictest, but for what would delete something: that waits until the policy reads.
#[test]
fn a_policy_only_a_newer_build_knows_is_the_strictest_there_is() {
    let newer = Document::new(&NewerPolicies {
        workspace_creation: Some(NewerWhoMay::Owners),
    });
    let mut content = OrganizationPoliciesContent::from_bytes(&newer.to_bytes()).unwrap();
    let policies = content.root();
    assert_eq!(policies.workspace_creation(), WhoMay::Administrators);
    // Which of them does not read isn't told, so what is unset beside it is strict too.
    assert!(!policies.shares_outside());
    assert_eq!(policies.link_sharing(), LinkSharing::Off);
    assert_eq!(policies.history_kept_for(), i64::MAX);

    // Nor does this build write over what a newer one chose.
    content.apply(&OrganizationPolicies::set_workspace_creation(Some(
        WhoMay::Everyone,
    )));
    let policies = content.root();
    assert_eq!(policies.workspace_creation(), WhoMay::Administrators);

    let newer = Document::new(&NewerOfflineSettings {
        policy: Some(NewerOffline::OnPremises),
    });
    let mut content = OfflineSettingsContent::from_bytes(&newer.to_bytes()).unwrap();
    content.apply(&OfflineSettings::set_on_lost_access(Some(
        LostAccess::Delete,
    )));
    let resolution = Resolution::resolve(ResolutionLayers {
        organization_policy: Some(content.root()),
        ..ResolutionLayers::default()
    });
    let choice = OfflineSettings::choice(&resolution, Uuid::from_u128(1), false);
    assert!(!choice.keep && choice.fixed);
    // Nothing is deleted on what could not be read: how long to wait first may be just that.
    assert_eq!(choice.on_lost_access, LostAccess::Keep);
}
