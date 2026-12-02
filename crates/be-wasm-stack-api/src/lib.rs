//! The block stack's API (plans/host_as_platform_adapter.md, step 5d3): the WIT world
//! `be3:stack/stack-instance` and the Rust generated from it. The stack's instance (crates/be-host-stack-instance)
//! exports `stack`, which its spawner, the root guest, calls; `be3:root` uses its `saving-state`.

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
        "about-host", "agents-area", "contacts-area", "recovery-area", "unlock-area", "core-view", "share-links-area", "invitations-area", "members-area", "organizations-area", "organizations-listed", "sessions-area",
    ],
    secret: ["password"],
});

pub use stack::{Account, StagedApp, StartConfig};
pub use types::{
    AboutHost, AccountRow, AgentCredentials, AgentRow, AgentsArea, BrowserSignIn, ContactCard,
    ContactMismatch, ContactRow, ContactsArea, CoreCommand, CoreFailure, CoreSecret, CoreView,
    CoreWait, DefaultServer, DiscardReason, EditorApp, HostedBlock, Invitation, InvitationRow,
    InvitationState, InvitationsArea, Leaving, MemberRole, MemberRow, MembersArea, NewAccount,
    OpenedEditor, OpenedIn, OrganizationRow, OrganizationsArea, OrganizationsListed,
    PairingApproval, PairingRequest, PanMode, PreviewPicture, ProfileRow, Reauthenticating,
    RecoveryArea, Refusal, RelayedFrames, RoleChange, SavingState, SecretCommand, ServerAccount,
    SessionKind, SessionRow, SessionsArea, SetAside, ShareAccess, ShareLinksArea, SharePreview,
    Shown, ShownBlock, ShownChild, ShownDialog, ShownPreview, SigningIn, SyncState, UnlockArea,
    UnsentEdit, ViewSize,
};
