//! The host's side of the boundary every guest is run through (be-wasm-guest-abi's WIT), generated
//! from it: `host`, what a guest calls, and `exports::program`, what its host calls. The browser's
//! worker answers the same in JavaScript (guest.js).

be_wasm_canonical_bindgen::host!(
    path: "../be-wasm-guest-abi/wit",
    world: "guest",
    types: ::be_wasm_guest_abi::bindings::be3::guest,
    within: canonical,
);
