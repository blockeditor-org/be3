//! The sandbox API, through which a guest spawns the modules it holds:
//! the WIT world `be3:sandbox/spawner` and the Rust generated from it, which a guest calls through
//! `guest::sandbox` and a host serves from `embed::sandbox::Call`
//! (projects/be3/crates/be-wasm-sandbox-host natively).

pub use be_wasm_ops as ops;

be_wasm_ops_bindgen::generate!({
    path: "wit",
    world: "spawner",
    deps: ["../be-wasm-ops/wit"],
    with: {
        "hash": [u8; 32],
        "module-id": [u8; 32],
    },
    encodings: {"hash": ::be_wasm_ops::wire::Bytes, "module-id": ::be_wasm_ops::wire::Bytes},
    copy: ["hash", "module-id"],
    standing: ["be3:sandbox/sandbox#[method]instance.next"],
});
