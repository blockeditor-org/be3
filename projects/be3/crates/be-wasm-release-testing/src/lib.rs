//! What a release web build does to a module that no other test's build does, since each of them
//! is a dev build: wasm-opt runs over it before wasm-bindgen does (projects/be3/buck/wasm/defs.bzl).
//! The module is the smallest that hands JavaScript a closure as be-host's does, so compiling it
//! again for a release costs little; web/index.html starts it and calls `run`.

#![cfg(target_arch = "wasm32")]

use js_sys::{Function, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = requestAnimationFrame)]
    fn request_animation_frame(function: &Function) -> i32;
}

/// Waits for a promise that only a closure JavaScript calls resolves. The closure takes a number,
/// so that it is reached through a function of a type nothing in the module calls: wasm-opt
/// empties such a function when it thinks the module is all there is, and leaves one of a type
/// the module calls anything by, as a closure that takes nothing is.
#[wasm_bindgen]
pub async fn run() -> Result<String, JsValue> {
    let promise = Promise::new(&mut |resolve: Function, _: Function| {
        let frame = Closure::once_into_js(move |time: f64| {
            resolve.call1(&JsValue::UNDEFINED, &time.into())
        });
        request_animation_frame(frame.unchecked_ref());
    });
    let time = JsFuture::from(promise).await?;
    match time.as_f64() {
        Some(_) => Ok("a release module's closure ran".to_owned()),
        None => Err("the closure was given no time".into()),
    }
}
