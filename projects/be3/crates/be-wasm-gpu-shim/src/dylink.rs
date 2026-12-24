use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn library_file_name(identity: &str) -> String {
    be_wasm_dylink::library_file_name(identity)
}

#[wasm_bindgen]
pub fn check_library(bytes: &[u8], identity: &str) -> Result<(), JsValue> {
    be_wasm_dylink::check_library(bytes, identity).map_err(|error| {
        js_sys::Error::new(&format!(
            "the library {identity} could not be loaded: {error}"
        ))
        .into()
    })
}
