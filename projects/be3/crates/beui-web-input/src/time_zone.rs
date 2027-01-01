//! Where the browser says the device is, which no event tells of: both web cores ask as each
//! frame starts.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    type Date;

    #[wasm_bindgen(constructor)]
    fn new() -> Date;

    #[wasm_bindgen(method, js_name = getTimezoneOffset)]
    fn minutes_behind(this: &Date) -> f64;
}

/// How far the local time is ahead of UTC now, in seconds.
pub fn utc_offset() -> i32 {
    (-Date::new().minutes_behind() * 60.0) as i32
}
