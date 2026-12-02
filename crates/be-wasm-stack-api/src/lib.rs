//! The block stack's API (plans/host_as_platform_adapter.md, step 5d3): the WIT world
//! `be3:stack/stack-instance` and the Rust generated from it. The stack's instance
//! (crates/be-host-stack-instance) exports `stack`, which its spawner, the root guest, calls;
//! `be3:root` uses its types: saving, the core's view and commands and the secrets it makes, and
//! the editors it opens.

pub use be_wasm_ops as ops;

be_wasm_ops_bindgen::generate!({
    path: "wit",
    world: "stack-instance",
    deps: ["../be-wasm-ops/wit"],
    with: {
        "uuid": [u8; 16],
        "hash": [u8; 32],
        "password": ::be_wasm_password::Password,
    },
    encodings: {"uuid": ::be_wasm_ops::wire::Bytes, "hash": ::be_wasm_ops::wire::Bytes},
    copy: ["uuid", "hash"],
    default: [
        "agents-area", "contacts-area", "recovery-area", "unlock-area", "core-view", "share-links-area", "invitations-area", "members-area", "organizations-area", "organizations-listed",
    ],
    secret: ["password"],
});

pub use stack::{Account, StagedApp, StartConfig};
pub use types::{
    AccountRow, AgentCredentials, AgentRow, AgentsArea, BrowserSignIn, ContactCard,
    ContactMismatch, ContactRow, ContactsArea, CoreCommand, CoreSecret, CoreView, CoreWait,
    DefaultServer, EditorApp, HeldLayers, Invitation, InvitationRow, InvitationState, InvitationsArea, LayerSettings, Leaving,
    MemberRole, MemberRow, MembersArea, NewAccount, Notice, OpenedEditor, OpenedIn,
    OrganizationRow, OrganizationsArea, OrganizationsListed, PairingApproval, PairingRequest,
    PanMode, PreviewPicture, PushEndpoint, PushService, Reauthenticating, RecoveryArea, Refusal,
    RelayedFrames, RoleChange, SavingState, SecretCommand, ServerAccount, SetAside, SettingsBlocks, SettingsKind,
    SettingsLayer, SettingsWrite, ShareAccess,
    ShareLinksArea, SharePreview, Shown, ShownBlock, ShownChild, ShownDialog, ShownNotices,
    ShownNotification, ShownPreview, SigningIn, SyncState, UnlockArea, UnsentEdit, ViewSize,
};
