//! The root guest's entry (plans/host_as_platform_adapter.md, The root guest): the WIT world
//! `be3:root/root` and the Rust generated from it. The root exports `frames`, whose `frame` the
//! host calls inline on its frame thread and steps until it answers (crates/be-wasm-root-host
//! natively), `input`, whose `deliver` hands it the window's input to route to its surfaces,
//! and `paintings`, what its own surfaces painted, for the host's tests; it imports `host`'s
//! `deadline` and `fonts`; the host also serves it the sandbox (crates/be-wasm-sandbox-api).

pub use be_wasm_ops as ops;

be_wasm_ops_bindgen::generate!({
    path: "wit",
    world: "root",
    deps: ["../be-wasm-ops/wit", "../be-wasm-stack-api/wit"],
    with: {
        "uuid": [u8; 16],
        "saving-state": ::be_wasm_stack_api::SavingState,
        "sync-state": ::be_wasm_stack_api::SyncState,
        "account-row": ::be_wasm_stack_api::AccountRow,
        "browser-sign-in": ::be_wasm_stack_api::BrowserSignIn,
        "signing-in": ::be_wasm_stack_api::SigningIn,
        "server-account": ::be_wasm_stack_api::ServerAccount,
        "new-account": ::be_wasm_stack_api::NewAccount,
        "pan-mode": ::be_wasm_stack_api::PanMode,
        "editor-app": ::be_wasm_stack_api::EditorApp,
        "shown-block": ::be_wasm_stack_api::ShownBlock,
        "shown": ::be_wasm_stack_api::Shown,
        "shown-dialog": ::be_wasm_stack_api::ShownDialog,
        "opened-editor": ::be_wasm_stack_api::OpenedEditor,
        "relayed-frames": ::be_wasm_stack_api::RelayedFrames,
        "opened-in": ::be_wasm_stack_api::OpenedIn,
        "shown-child": ::be_wasm_stack_api::ShownChild,
        "preview-picture": ::be_wasm_stack_api::PreviewPicture,
        "shown-preview": ::be_wasm_stack_api::ShownPreview,
        "view-size": ::be_wasm_stack_api::ViewSize,
        "refusal": ::be_wasm_stack_api::Refusal,
        "set-aside": ::be_wasm_stack_api::SetAside,
        "unsent-edit": ::be_wasm_stack_api::UnsentEdit,
        "core-wait": ::be_wasm_stack_api::CoreWait,
        "organization-row": ::be_wasm_stack_api::OrganizationRow,
        "organizations-listed": ::be_wasm_stack_api::OrganizationsListed,
        "invitation": ::be_wasm_stack_api::Invitation,
        "organizations-area": ::be_wasm_stack_api::OrganizationsArea,
        "reauthenticating": ::be_wasm_stack_api::Reauthenticating,
        "invitation-state": ::be_wasm_stack_api::InvitationState,
        "invitation-row": ::be_wasm_stack_api::InvitationRow,
        "invitations-area": ::be_wasm_stack_api::InvitationsArea,
        "member-role": ::be_wasm_stack_api::MemberRole,
        "member-row": ::be_wasm_stack_api::MemberRow,
        "members-area": ::be_wasm_stack_api::MembersArea,
        "agent-row": ::be_wasm_stack_api::AgentRow,
        "agents-area": ::be_wasm_stack_api::AgentsArea,
        "agent-credentials": ::be_wasm_stack_api::AgentCredentials,
        "role-change": ::be_wasm_stack_api::RoleChange,
        "contact-card": ::be_wasm_stack_api::ContactCard,
        "contact-mismatch": ::be_wasm_stack_api::ContactMismatch,
        "contact-row": ::be_wasm_stack_api::ContactRow,
        "contacts-area": ::be_wasm_stack_api::ContactsArea,
        "share-access": ::be_wasm_stack_api::ShareAccess,
        "share-preview": ::be_wasm_stack_api::SharePreview,
        "share-links-area": ::be_wasm_stack_api::ShareLinksArea,
        "leaving": ::be_wasm_stack_api::Leaving,
        "recovery-area": ::be_wasm_stack_api::RecoveryArea,
        "unlock-area": ::be_wasm_stack_api::UnlockArea,
        "pairing-request": ::be_wasm_stack_api::PairingRequest,
        "pairing-approval": ::be_wasm_stack_api::PairingApproval,
        "core-secret": ::be_wasm_stack_api::CoreSecret,
        "core-view": ::be_wasm_stack_api::CoreView,
        "default-server": ::be_wasm_stack_api::DefaultServer,
        "core-command": ::be_wasm_stack_api::CoreCommand,
        "secret-command": ::be_wasm_stack_api::SecretCommand,
        "password": ::be_wasm_password::Password,
    },
    encodings: {"uuid": ::be_wasm_ops::wire::Bytes},
    copy: ["uuid"],
    default: [
        "memory-minutes", "host-view", "sessions-area", "about-host",
    ],
    secret: ["password"],
});

/// Defined by the stack's instance, which says them (`be3:stack`).
pub use be_wasm_stack_api::{
    AccountRow, AgentCredentials, AgentRow, AgentsArea, BrowserSignIn, ContactCard,
    ContactMismatch, ContactRow, ContactsArea, CoreCommand, CoreSecret, CoreView, CoreWait,
    DefaultServer, EditorApp, Invitation, InvitationRow, InvitationState, InvitationsArea, Leaving,
    MemberRole, MemberRow, MembersArea, NewAccount, OpenedEditor, OpenedIn, OrganizationRow,
    OrganizationsArea, OrganizationsListed, PairingApproval, PairingRequest, PanMode,
    PreviewPicture, Reauthenticating, RecoveryArea, Refusal, RelayedFrames, RoleChange,
    SavingState, SecretCommand, ServerAccount, SetAside, ShareAccess, ShareLinksArea, SharePreview,
    Shown, ShownBlock, ShownChild, ShownDialog, ShownPreview, SigningIn, SyncState, UnlockArea,
    UnsentEdit, ViewSize,
};
pub use frames::{FrameDone, FrameRequest, HostInput, WindowSize};
pub use host::{
    AboutHost, BlockCatalog, CoreFailure, DiscardReason, DisplayQuestion, DisplayState,
    HostCommand, HostStatistics, HostView, HostedBlock, KeptThumbnail, LockState, MemoryMinutes,
    MemoryPoint, Notice, NoticeAction, OpenableBlock, PowerAction, ProfileRow, SessionKind,
    SessionRow, SessionsArea, ShownNotices, StagedApp, StatisticRow, ThumbnailAnswer, ViewRect,
};
