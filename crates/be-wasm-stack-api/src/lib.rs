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
    secret: ["password"],
});

pub use stack::{Account, CoreCommand, CoreView, StagedApp, StartConfig};
pub use types::{
    AccountRow, BrowserSignIn, EditorApp, NewAccount, OpenedEditor, OpenedIn, PanMode,
    PreviewPicture, RelayedFrames, SavingState, ServerAccount, Shown, ShownBlock, ShownChild,
    ShownDialog, ShownPreview, SigningIn, SyncState, ViewSize,
};
