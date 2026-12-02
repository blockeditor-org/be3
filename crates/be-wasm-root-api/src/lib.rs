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
        "password": ::be_wasm_password::Password,
    },
    encodings: {"uuid": ::be_wasm_ops::wire::Bytes},
    copy: ["uuid"],
    default: [
        "about-host", "agents-area", "memory-minutes", "contacts-area", "recovery-area", "unlock-area", "core-view", "share-links-area", "invitations-area", "members-area", "organizations-area", "organizations-listed", "sessions-area",
    ],
    secret: ["password"],
});

/// Defined by the stack's instance, which says them (`be3:stack`).
pub use be_wasm_stack_api::{
    AccountRow, BrowserSignIn, EditorApp, NewAccount, OpenedEditor, OpenedIn, PanMode,
    PreviewPicture, RelayedFrames, SavingState, ServerAccount, Shown, ShownBlock, ShownChild,
    ShownDialog, ShownPreview, SigningIn, SyncState, ViewSize,
};
pub use frames::{FrameDone, FrameRequest, HostInput, WindowSize};
pub use host::{
    AboutHost, AgentCredentials, AgentRow, AgentsArea, BlockCatalog, ContactCard, ContactMismatch,
    ContactRow, ContactsArea, CoreCommand, CoreFailure, CoreSecret, CoreView, CoreWait,
    DefaultServer, DiscardReason, DisplayQuestion, DisplayState, HostStatistics, HostedBlock,
    Invitation, InvitationRow, InvitationState, InvitationsArea, KeptThumbnail, Leaving, LockState,
    MemberRole, MemberRow, MembersArea, MemoryMinutes, MemoryPoint, Notice, NoticeAction,
    OpenableBlock, OrganizationRow, OrganizationsArea, OrganizationsListed, PairingApproval,
    PairingRequest, PowerAction, ProfileRow, Reauthenticating, RecoveryArea, Refusal, RoleChange,
    SecretCommand, SessionKind, SessionRow, SessionsArea, SetAside, ShareAccess, ShareLinksArea,
    SharePreview, ShownNotices, StagedApp, StatisticRow, ThumbnailAnswer, UnlockArea, UnsentEdit,
    ViewRect,
};
