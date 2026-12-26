//! The host's side of be-wasm-gpu-abi's WIT, generated from it: an object is named by its handle in
//! this crate's tables, never by the guest's.

be_wasm_canonical_bindgen::host!(
    path: "../be-wasm-gpu-abi/wit",
    world: "gpu",
    types: ::be_wasm_gpu_abi,
    within: canonical,
);
