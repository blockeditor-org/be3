//! The host's side of the boundary a game is run through (tabletop-api's WIT), generated from it.

be_wasm_canonical_bindgen::host!(
    path: "../tabletop-api/wit",
    world: "game",
    types: ::tabletop_api::guest::bindings::tabletop::game,
    within: canonical,
);
